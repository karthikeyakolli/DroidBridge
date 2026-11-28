pub mod adb;
pub mod bridge_client;
pub mod connection_manager;
pub mod input;
pub mod mirror_manager;
pub mod models;
pub mod player_ipc;
pub mod video_decoder;
pub mod wireless_manager;

use crate::adb::{detect_bundled_apk, SystemCommandRunner};
use crate::connection_manager::{ConnectionState, SharedConnectionState};
use crate::input::capture_manager::InputCaptureManager;
use crate::input::config_store::{default_sqlite_path, InputConfigStore};
use crate::input::controller_delivery::{
    spawn_controller_runtime_loop, ControllerDeliveryEngine, ControllerLiveState,
    InputSourceToggleState,
};
use crate::input::models::{
    ControlMode, ControlProfile, ControlSessionStatus, InputTriggerKind,
};
use crate::input::unified_manager::{
    validate_controller_mapping, ControllerMappingConfig, InputDeviceInfo, InputDevicePreference,
    MappingValidationResult, UnifiedInputManager, UnifiedInputSummary,
};
use crate::mirror_manager::MirrorManager;
use crate::models::{
    AdbDevice, AdbEnvironmentStatus, ConnectionSessionInfo, DesktopSettings, KnownDevicePreference,
    MirrorConfig, MirrorEnvironmentStatus, MirrorPhase, MirrorSessionInfo, WirelessStateInfo,
};
use crate::player_ipc::{
    now_ms, validate_dashboard_command, validate_player_event, DashboardToPlayerCommandKind,
    DashboardToPlayerMessage, PlayerIpcCoordinator, PlayerLifecyclePhase, PlayerManagerStatus,
    PlayerToDashboardEventKind, PlayerToDashboardMessage, SharedPlayerCoordinator,
    PLAYER_IPC_PROTOCOL_VERSION,
};
use crate::wireless_manager::WirelessManager;
use droidbridge_protocol::DeviceStatusPayload;
use std::sync::Arc;
use tauri::{Emitter, Manager, RunEvent, State, WindowEvent};

pub type SharedMirrorManager = Arc<MirrorManager>;
pub type SharedInputManager = Arc<InputCaptureManager>;
pub type SharedUnifiedInputManager = Arc<UnifiedInputManager>;
pub type SharedControllerDelivery = Arc<ControllerDeliveryEngine>;
pub type SharedWirelessManager = Arc<WirelessManager<SystemCommandRunner>>;

pub struct StartupNoticeState(pub Option<String>);

#[tauri::command]
async fn get_startup_notice(notice: State<'_, StartupNoticeState>) -> Result<Option<String>, String> {
    Ok(notice.0.clone())
}

async fn sync_companion_flags(
    state: &SharedConnectionState,
    mirror: &SharedMirrorManager,
    input: &SharedInputManager,
) {
    let m = mirror.get_status().await;
    let c = input.get_status(mirror).await;
    let mirror_active = matches!(m.phase, MirrorPhase::Starting | MirrorPhase::Streaming);
    state.sync_session_context(mirror_active, c.active).await;
}

#[tauri::command]
async fn check_environment(
    state: State<'_, SharedConnectionState>,
) -> Result<AdbEnvironmentStatus, String> {
    let settings = state.get_settings().await;
    Ok(state.adb.check_environment(&settings).await)
}

#[tauri::command]
async fn list_devices(
    state: State<'_, SharedConnectionState>,
    wireless: State<'_, SharedWirelessManager>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
) -> Result<Vec<AdbDevice>, String> {
    let settings = state.get_settings().await;
    let devices = state.adb.list_devices(&settings).await?;

    // Detect wireless drops / revoked auth and clean up dependent sessions automatically
    if let Some(lost_serial) = wireless.sync_health_with_devices(&devices).await {
        input.stop_if_serial(&lost_serial).await;
        mirror.stop_if_serial(&lost_serial).await;
        let conn_serial = state.get_session_state().await.device_serial;
        if conn_serial.as_deref() == Some(lost_serial.as_str()) {
            let _ = state.disconnect_session().await;
        }
    }

    // Also detect USB device unplug / revoked authorization during an active session
    let session = state.get_session_state().await;
    if let Some(active_serial) = session.device_serial.as_deref() {
        if !active_serial.starts_with("loopback:") {
            let still_authorized = devices.iter().any(|d| {
                d.serial == active_serial && d.state == crate::models::AdbDeviceState::Device
            });
            if !still_authorized {
                input.stop_if_serial(active_serial).await;
                mirror.stop_if_serial(active_serial).await;
                let _ = state.disconnect_session().await;
            }
        }
    }

    Ok(devices)
}

#[tauri::command]
async fn install_companion(
    state: State<'_, SharedConnectionState>,
    serial: String,
) -> Result<String, String> {
    let settings = state.get_settings().await;
    let apk = detect_bundled_apk(settings.companion_apk_path_override.as_deref()).ok_or_else(
        || {
            "Companion APK not found. Build the Android debug APK or set an APK path in Settings."
                .to_string()
        },
    )?;
    state.adb.install_companion(&settings, &serial, &apk).await
}

#[tauri::command]
async fn launch_companion(
    state: State<'_, SharedConnectionState>,
    serial: String,
) -> Result<String, String> {
    let settings = state.get_settings().await;
    state.adb.launch_companion(&settings, &serial).await
}

#[tauri::command]
async fn begin_usb_connection(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
    serial: String,
) -> Result<ConnectionSessionInfo, String> {
    match state.begin_usb_connection(serial.clone()).await {
        Ok(session) => Ok(session),
        Err(err) => {
            input.stop_if_serial(&serial).await;
            mirror.stop_if_serial(&serial).await;
            Err(err)
        }
    }
}

#[tauri::command]
async fn smart_connect_device(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
    serial: String,
) -> Result<ConnectionSessionInfo, String> {
    match state.smart_connect_device(serial.clone()).await {
        Ok(session) => Ok(session),
        Err(err) => {
            input.stop_if_serial(&serial).await;
            mirror.stop_if_serial(&serial).await;
            Err(err)
        }
    }
}

#[tauri::command]
async fn begin_direct_connection(
    state: State<'_, SharedConnectionState>,
    host: String,
    port: u16,
) -> Result<ConnectionSessionInfo, String> {
    state.begin_direct_connection(host, port).await
}

#[tauri::command]
async fn submit_pairing_code(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
    pairing_code: String,
) -> Result<ConnectionSessionInfo, String> {
    let serial = state.get_session_state().await.device_serial;
    match state.submit_pairing_code(pairing_code).await {
        Ok(session) => {
            sync_companion_flags(&state, &mirror, &input).await;
            Ok(session)
        }
        Err(err) => {
            if err.contains("AuthLocked") || err.contains("AuthExpired") {
                if let Some(s) = serial {
                    input.stop_if_serial(&s).await;
                    mirror.stop_if_serial(&s).await;
                }
            }
            Err(err)
        }
    }
}

#[tauri::command]
async fn refresh_device_status(
    state: State<'_, SharedConnectionState>,
) -> Result<DeviceStatusPayload, String> {
    state.refresh_device_status().await
}

#[tauri::command]
async fn ping_companion(state: State<'_, SharedConnectionState>) -> Result<u64, String> {
    state.ping_companion().await
}

#[tauri::command]
async fn disconnect_session(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
) -> Result<ConnectionSessionInfo, String> {
    let prev_serial = state.get_session_state().await.device_serial;
    if let Some(s) = prev_serial {
        input.stop_if_serial(&s).await;
        mirror.stop_if_serial(&s).await;
    }
    state.disconnect_session().await
}

#[tauri::command]
async fn get_session_state(
    state: State<'_, SharedConnectionState>,
) -> Result<ConnectionSessionInfo, String> {
    Ok(state.get_session_state().await)
}

#[tauri::command]
async fn get_settings(state: State<'_, SharedConnectionState>) -> Result<DesktopSettings, String> {
    Ok(state.get_settings().await)
}

#[tauri::command]
async fn update_settings(
    state: State<'_, SharedConnectionState>,
    settings: DesktopSettings,
) -> Result<DesktopSettings, String> {
    Ok(state.update_settings(settings).await)
}

#[tauri::command]
async fn check_mirror_environment(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
) -> Result<MirrorEnvironmentStatus, String> {
    let settings = state.get_settings().await;
    let runner = SystemCommandRunner;
    Ok(mirror.check_environment(&runner, &settings).await)
}

#[tauri::command]
async fn get_mirror_status(
    mirror: State<'_, SharedMirrorManager>,
    delivery: State<'_, SharedControllerDelivery>,
) -> Result<MirrorSessionInfo, String> {
    let status = mirror.get_status().await;
    if let (Some(w), Some(h)) = (status.stream_width, status.stream_height) {
        let _ = delivery
            .set_display_geometry(w, h, &status.orientation)
            .await;
    }
    Ok(status)
}

#[tauri::command]
async fn start_mirroring(
    app: tauri::AppHandle,
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
    delivery: State<'_, SharedControllerDelivery>,
    serial: String,
    config: MirrorConfig,
) -> Result<MirrorSessionInfo, String> {
    let settings = state.get_settings().await;
    let started = mirror
        .start_mirroring(&state.adb, &settings, serial, config)
        .await?;
    sync_companion_flags(&state, &mirror, &input).await;
    if let (Some(w), Some(h)) = (started.stream_width, started.stream_height) {
        let _ = delivery
            .set_display_geometry(w, h, &started.orientation)
            .await;
    }
    if app.get_webview_window("player").is_some() {
        let cmd = DashboardToPlayerMessage {
            version: PLAYER_IPC_PROTOCOL_VERSION,
            message_id: format!("d2p-{}", uuid::Uuid::new_v4()),
            session_id: started
                .device_serial
                .clone()
                .unwrap_or_else(|| "none".to_string()),
            kind: DashboardToPlayerCommandKind::PlayerSessionAvailable,
            timestamp_ms: now_ms(),
            payload: serde_json::json!({ "wsPort": started.ws_port }),
        };
        let _ = app.emit_to("player", "player://command", &cmd);
    }
    Ok(started)
}

#[tauri::command]
async fn stop_mirroring(
    app: tauri::AppHandle,
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
) -> Result<MirrorSessionInfo, String> {
    input.release_all_inputs().await;
    let stopped = mirror.stop_mirroring().await?;
    sync_companion_flags(&state, &mirror, &input).await;
    if app.get_webview_window("player").is_some() {
        let cmd = DashboardToPlayerMessage {
            version: PLAYER_IPC_PROTOCOL_VERSION,
            message_id: format!("d2p-{}", uuid::Uuid::new_v4()),
            session_id: stopped
                .device_serial
                .clone()
                .unwrap_or_else(|| "none".to_string()),
            kind: DashboardToPlayerCommandKind::PlayerSessionEnded,
            timestamp_ms: now_ms(),
            payload: serde_json::json!({}),
        };
        let _ = app.emit_to("player", "player://command", &cmd);
    }
    Ok(stopped)
}

// ─── Player Window IPC ──────────────────────────────────────────────────────

/// Open (or focus) the independent Player window.
/// Returns the current ws_port so the player can connect immediately.
#[tauri::command]
async fn open_player_window(
    app: tauri::AppHandle,
    mirror: State<'_, SharedMirrorManager>,
    player_coord: State<'_, SharedPlayerCoordinator>,
) -> Result<Option<u16>, String> {
    let status = mirror.get_status().await;
    let session_id = status
        .device_serial
        .clone()
        .unwrap_or_else(|| "no-session".to_string());

    // Prevent duplicate Player instances: if it already exists, focus it.
    if let Some(w) = app.get_webview_window("player") {
        let _ = w.set_focus();
        let mut coord = player_coord.lock().await;
        coord.status.window_open = true;
        coord.status.phase = PlayerLifecyclePhase::Running;
        coord.status.ws_port = status.ws_port;
        coord.status.device_serial = status.device_serial.clone();
        coord.status.session_id = Some(session_id);
        return Ok(status.ws_port);
    }

    {
        let mut coord = player_coord.lock().await;
        coord.status.phase = PlayerLifecyclePhase::Starting;
        coord.status.last_error = None;
        coord.status.ws_port = status.ws_port;
        coord.status.device_serial = status.device_serial.clone();
        coord.status.session_id = Some(session_id.clone());
    }

    // Create a new top-level Player window pointing to the #/player hash route.
    let build_res = tauri::WebviewWindowBuilder::new(
        &app,
        "player",
        tauri::WebviewUrl::App("index.html#/player".into()),
    )
    .title("DroidBridge Player")
    .inner_size(540.0, 1140.0)
    .min_inner_size(320.0, 480.0)
    .resizable(true)
    .decorations(true)
    .background_color(tauri::window::Color(11, 16, 24, 255))
    .build();

    match build_res {
        Ok(_player) => {
            let mut coord = player_coord.lock().await;
            coord.status.window_open = true;
            coord.status.phase = PlayerLifecyclePhase::Running;
            let cmd = DashboardToPlayerMessage {
                version: PLAYER_IPC_PROTOCOL_VERSION,
                message_id: format!("d2p-{}", uuid::Uuid::new_v4()),
                session_id,
                kind: DashboardToPlayerCommandKind::PlayerStart,
                timestamp_ms: now_ms(),
                payload: serde_json::json!({ "wsPort": status.ws_port }),
            };
            let _ = app.emit_to("player", "player://command", &cmd);
            Ok(status.ws_port)
        }
        Err(e) => {
            let msg = e.to_string();
            let mut coord = player_coord.lock().await;
            coord.status.window_open = false;
            coord.status.phase = PlayerLifecyclePhase::Error;
            coord.status.last_error = Some(msg.clone());
            Err(msg)
        }
    }
}

/// Close the player window without stopping the Android capture/streaming session.
#[tauri::command]
async fn close_player_window(
    app: tauri::AppHandle,
    player_coord: State<'_, SharedPlayerCoordinator>,
) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("player") {
        w.close().map_err(|e| e.to_string())?;
    }
    let mut coord = player_coord.lock().await;
    coord.status.window_open = false;
    coord.status.phase = PlayerLifecyclePhase::Closed;
    coord.status.fullscreen = false;
    Ok(())
}

/// Return whether the player window is currently open.
#[tauri::command]
async fn get_player_window_state(app: tauri::AppHandle) -> Result<bool, String> {
    Ok(app.get_webview_window("player").is_some())
}

/// Return full tracked Player manager status.
#[tauri::command]
async fn get_player_manager_status(
    app: tauri::AppHandle,
    mirror: State<'_, SharedMirrorManager>,
    player_coord: State<'_, SharedPlayerCoordinator>,
) -> Result<PlayerManagerStatus, String> {
    let window_open = app.get_webview_window("player").is_some();
    let m = mirror.get_status().await;
    let mut coord = player_coord.lock().await;
    coord.status.window_open = window_open;
    coord.status.ws_port = m.ws_port;
    coord.status.device_serial = m.device_serial;
    if !window_open && coord.status.phase == PlayerLifecyclePhase::Running {
        coord.status.phase = PlayerLifecyclePhase::Closed;
        coord.status.fullscreen = false;
    }
    Ok(coord.status.clone())
}

/// Set fullscreen on the player window.
#[tauri::command]
async fn set_player_fullscreen(
    app: tauri::AppHandle,
    player_coord: State<'_, SharedPlayerCoordinator>,
    fullscreen: bool,
) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("player") {
        w.set_fullscreen(fullscreen).map_err(|e| e.to_string())?;
        let mut coord = player_coord.lock().await;
        coord.status.fullscreen = fullscreen;
    }
    Ok(())
}

/// Toggle Always-on-Top on the player window.
#[tauri::command]
async fn set_player_always_on_top(
    app: tauri::AppHandle,
    player_coord: State<'_, SharedPlayerCoordinator>,
    always_on_top: bool,
) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("player") {
        w.set_always_on_top(always_on_top).map_err(|e| e.to_string())?;
        let mut coord = player_coord.lock().await;
        coord.status.always_on_top = always_on_top;
    }
    Ok(())
}

/// Send a validated, deduplicated Dashboard -> Player IPC command.
#[tauri::command]
async fn send_dashboard_to_player_command(
    app: tauri::AppHandle,
    player_coord: State<'_, SharedPlayerCoordinator>,
    message: DashboardToPlayerMessage,
) -> Result<bool, String> {
    validate_dashboard_command(&message)?;
    {
        let mut coord = player_coord.lock().await;
        if !coord.dedup.check_and_record(&message.message_id) {
            return Ok(false);
        }
    }
    if app.get_webview_window("player").is_none() {
        return Ok(false);
    }
    app.emit_to("player", "player://command", &message)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Send a validated, deduplicated Player -> Dashboard IPC event.
#[tauri::command]
async fn send_player_to_dashboard_event(
    app: tauri::AppHandle,
    player_coord: State<'_, SharedPlayerCoordinator>,
    message: PlayerToDashboardMessage,
) -> Result<bool, String> {
    validate_player_event(&message)?;
    {
        let mut coord = player_coord.lock().await;
        if !coord.dedup.check_and_record(&message.message_id) {
            return Ok(false);
        }
        match message.kind {
            PlayerToDashboardEventKind::PlayerReady => {
                coord.status.phase = PlayerLifecyclePhase::Running;
                coord.status.window_open = true;
                coord.status.last_error = None;
            }
            PlayerToDashboardEventKind::PlayerClosed => {
                coord.status.phase = PlayerLifecyclePhase::Closed;
                coord.status.window_open = false;
                coord.status.fullscreen = false;
            }
            PlayerToDashboardEventKind::PlayerError => {
                coord.status.phase = PlayerLifecyclePhase::Error;
                if let Some(err) = message.payload.get("error").and_then(|v| v.as_str()) {
                    coord.status.last_error = Some(err.to_string());
                }
            }
            PlayerToDashboardEventKind::PlayerFpsReport => {
                if let Some(fps) = message.payload.get("fps").and_then(|v| v.as_f64()) {
                    coord.status.last_fps = fps;
                }
                if let Some(frames) = message.payload.get("renderedFrames").and_then(|v| v.as_u64()) {
                    coord.status.rendered_frames = frames;
                }
            }
            _ => {}
        }
    }
    if app.get_webview_window("main").is_some() {
        let _ = app.emit_to("main", "player://event", &message);
    }
    Ok(true)
}

/// Send an Android navigation / system keyevent (e.g. Back=4, Home=3, Recents=187) via ADB.
#[tauri::command]
async fn send_android_keyevent(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    keycode: i32,
) -> Result<(), String> {
    let serial = match mirror.get_status().await.device_serial {
        Some(s) => s,
        None => state
            .get_session_state()
            .await
            .device_serial
            .ok_or_else(|| "No active Android device for keyevent.".to_string())?,
    };
    let settings = state.get_settings().await;
    let adb_exe = crate::adb::detect_adb_executable(settings.adb_path_override.as_deref())
        .ok_or_else(|| "ADB executable not found.".to_string())?;
    let out = crate::adb::CommandRunner::run(
        &SystemCommandRunner,
        &adb_exe.to_string_lossy(),
        &[
            "-s".to_string(),
            serial,
            "shell".to_string(),
            "input".to_string(),
            "keyevent".to_string(),
            keycode.to_string(),
        ],
    )
    .await?;
    if !out.success {
        return Err(format!("ADB keyevent failed: {}", out.stderr.trim()));
    }
    Ok(())
}

fn decode_base64_simple(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b == b'=' || b.is_ascii_whitespace() {
            continue;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("Invalid base64 character in screenshot.".to_string()),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// Save a base64-encoded PNG screenshot from the Player canvas to Pictures/DroidBridge.
#[tauri::command]
async fn save_player_screenshot(
    app: tauri::AppHandle,
    png_base64: String,
) -> Result<String, String> {
    let clean = png_base64
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(&png_base64);
    let bytes = decode_base64_simple(clean)?;
    let base_dir = app
        .path()
        .picture_dir()
        .or_else(|_| app.path().home_dir())
        .map_err(|e| format!("Could not determine Pictures directory: {e}"))?;
    let out_dir = base_dir.join("DroidBridge");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let filename = format!("droidbridge-player-{}.png", now_ms());
    let path = out_dir.join(filename);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
async fn focus_mirror_window(mirror: State<'_, SharedMirrorManager>) -> Result<(), String> {
    mirror.focus_mirror_window().await
}

#[tauri::command]
async fn toggle_mirror_fullscreen(
    mirror: State<'_, SharedMirrorManager>,
) -> Result<MirrorSessionInfo, String> {
    mirror.toggle_fullscreen().await
}

#[tauri::command]
async fn list_control_profiles(
    input: State<'_, SharedInputManager>,
) -> Result<Vec<ControlProfile>, String> {
    input.list_profiles().await
}

#[tauri::command]
async fn create_control_profile(
    input: State<'_, SharedInputManager>,
    name: String,
    target_app_id: Option<String>,
    reference_width: u32,
    reference_height: u32,
) -> Result<ControlProfile, String> {
    input
        .create_profile(name, target_app_id, reference_width, reference_height)
        .await
}

#[tauri::command]
async fn save_control_profile(
    input: State<'_, SharedInputManager>,
    profile: ControlProfile,
) -> Result<ControlProfile, String> {
    input.save_profile(profile).await
}

#[tauri::command]
async fn delete_control_profile(
    input: State<'_, SharedInputManager>,
    id: String,
) -> Result<Vec<ControlProfile>, String> {
    input.delete_profile(&id).await
}

#[tauri::command]
async fn rename_control_profile(
    input: State<'_, SharedInputManager>,
    id: String,
    new_name: String,
    target_app_id: Option<String>,
) -> Result<ControlProfile, String> {
    input.rename_profile(&id, new_name, target_app_id).await
}

#[tauri::command]
async fn duplicate_control_profile(
    input: State<'_, SharedInputManager>,
    id: String,
    new_name: Option<String>,
) -> Result<ControlProfile, String> {
    input.duplicate_profile(&id, new_name).await
}

#[tauri::command]
async fn restore_default_control_profile(
    input: State<'_, SharedInputManager>,
) -> Result<ControlProfile, String> {
    input.restore_default_profile().await
}

#[tauri::command]
async fn select_control_profile(
    input: State<'_, SharedInputManager>,
    id: String,
) -> Result<ControlProfile, String> {
    input.select_profile(&id).await
}

#[tauri::command]
async fn export_control_profile(
    input: State<'_, SharedInputManager>,
    id: String,
) -> Result<String, String> {
    input.export_profile_json(&id).await
}

#[tauri::command]
async fn import_control_profile(
    input: State<'_, SharedInputManager>,
    raw_json: String,
) -> Result<ControlProfile, String> {
    input.import_profile_json(&raw_json).await
}

#[tauri::command]
async fn get_control_status(
    input: State<'_, SharedInputManager>,
    mirror: State<'_, SharedMirrorManager>,
) -> Result<ControlSessionStatus, String> {
    Ok(input.get_status(&mirror).await)
}

#[tauri::command]
async fn start_control_session(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
    serial: String,
) -> Result<ControlSessionStatus, String> {
    let settings = state.get_settings().await;
    let status = input
        .start_control_session(&state.adb, &settings, &mirror, serial)
        .await?;
    sync_companion_flags(&state, &mirror, &input).await;
    Ok(status)
}

#[tauri::command]
async fn stop_control_session(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
) -> Result<ControlSessionStatus, String> {
    let status = input.stop_control_session().await;
    sync_companion_flags(&state, &mirror, &input).await;
    Ok(status)
}

#[tauri::command]
async fn set_control_mode(
    input: State<'_, SharedInputManager>,
    mirror: State<'_, SharedMirrorManager>,
    mode: ControlMode,
) -> Result<ControlSessionStatus, String> {
    input.set_mode(mode, &mirror).await
}

#[tauri::command]
async fn dispatch_input_event(
    input: State<'_, SharedInputManager>,
    trigger_kind: InputTriggerKind,
    code: String,
    pressed: bool,
) -> Result<bool, String> {
    input.dispatch_input_event(trigger_kind, code, pressed).await
}

#[tauri::command]
async fn release_all_inputs(input: State<'_, SharedInputManager>) -> Result<(), String> {
    input.release_all_inputs().await;
    Ok(())
}

#[tauri::command]
async fn inject_direct_touch(
    input: State<'_, SharedInputManager>,
    norm_x: f64,
    norm_y: f64,
    action: String,
) -> Result<(), String> {
    input.inject_direct_touch(norm_x, norm_y, &action).await
}

// ─── Unified Input Manager IPC (Phase 3.1) ──────────────────────────────────

#[tauri::command]
async fn list_unified_input_devices(
    unified: State<'_, SharedUnifiedInputManager>,
) -> Result<Vec<InputDeviceInfo>, String> {
    Ok(unified.list_devices().await)
}

#[tauri::command]
async fn register_unified_input_device(
    unified: State<'_, SharedUnifiedInputManager>,
    device: InputDeviceInfo,
) -> Result<InputDeviceInfo, String> {
    unified.register_device(device).await
}

#[tauri::command]
async fn disconnect_unified_input_device(
    unified: State<'_, SharedUnifiedInputManager>,
    device_id: String,
) -> Result<Option<InputDeviceInfo>, String> {
    unified.disconnect_device(&device_id).await
}

#[tauri::command]
async fn update_input_device_preferences(
    unified: State<'_, SharedUnifiedInputManager>,
    device_id: String,
    deadzone: f64,
    sensitivity: f64,
    active_profile_id: Option<String>,
) -> Result<InputDevicePreference, String> {
    unified
        .update_device_preferences(&device_id, deadzone, sensitivity, active_profile_id)
        .await
}

#[tauri::command]
async fn list_controller_mappings(
    unified: State<'_, SharedUnifiedInputManager>,
) -> Result<Vec<ControllerMappingConfig>, String> {
    unified.list_controller_mappings().await
}

#[tauri::command]
async fn save_controller_mapping(
    unified: State<'_, SharedUnifiedInputManager>,
    config: ControllerMappingConfig,
) -> Result<ControllerMappingConfig, String> {
    unified.save_controller_mapping(config).await
}

#[tauri::command]
async fn delete_controller_mapping(
    unified: State<'_, SharedUnifiedInputManager>,
    id: String,
) -> Result<Vec<ControllerMappingConfig>, String> {
    unified.delete_controller_mapping(&id).await
}

#[tauri::command]
async fn duplicate_controller_mapping(
    unified: State<'_, SharedUnifiedInputManager>,
    id: String,
    new_name: Option<String>,
) -> Result<ControllerMappingConfig, String> {
    unified.duplicate_controller_mapping(&id, new_name).await
}

#[tauri::command]
async fn rename_controller_mapping(
    unified: State<'_, SharedUnifiedInputManager>,
    id: String,
    new_name: String,
) -> Result<ControllerMappingConfig, String> {
    unified.rename_controller_mapping(&id, new_name).await
}

#[tauri::command]
async fn export_controller_mapping(
    unified: State<'_, SharedUnifiedInputManager>,
    id: String,
) -> Result<String, String> {
    unified.export_controller_mapping(&id).await
}

#[tauri::command]
async fn import_controller_mapping(
    unified: State<'_, SharedUnifiedInputManager>,
    raw_json: String,
) -> Result<ControllerMappingConfig, String> {
    unified.import_controller_mapping(&raw_json).await
}

#[tauri::command]
async fn validate_controller_mapping_cmd(
    config: ControllerMappingConfig,
) -> Result<MappingValidationResult, String> {
    Ok(validate_controller_mapping(&config))
}

#[tauri::command]
async fn select_active_controller_mapping(
    unified: State<'_, SharedUnifiedInputManager>,
    input: State<'_, SharedInputManager>,
    delivery: State<'_, SharedControllerDelivery>,
    device_id: String,
    mapping_id: String,
) -> Result<InputDevicePreference, String> {
    let list = unified.list_controller_mappings().await?;
    let target = list
        .into_iter()
        .find(|m| m.id == mapping_id)
        .ok_or_else(|| format!("Controller profile `{mapping_id}` not found."))?;
    let validation = validate_controller_mapping(&target);
    if !validation.valid {
        return Err(validation.errors.join(" "));
    }
    let sink = input.sink();
    unified.reset_device_runtime_state(&device_id).await;
    delivery.cleanup_device(sink.as_ref(), &device_id).await;
    unified
        .update_device_preferences(
            &device_id,
            target.deadzone,
            target.sensitivity,
            Some(target.id),
        )
        .await
}

#[tauri::command]
async fn get_unified_input_summary(
    unified: State<'_, SharedUnifiedInputManager>,
) -> Result<UnifiedInputSummary, String> {
    Ok(unified.get_summary().await)
}

#[tauri::command]
async fn get_controller_live_states(
    delivery: State<'_, SharedControllerDelivery>,
) -> Result<Vec<ControllerLiveState>, String> {
    Ok(delivery.get_live_states().await)
}

#[tauri::command]
async fn get_input_source_toggles(
    delivery: State<'_, SharedControllerDelivery>,
) -> Result<InputSourceToggleState, String> {
    Ok(delivery.get_source_toggles().await)
}

#[tauri::command]
async fn set_input_source_toggles(
    unified: State<'_, SharedUnifiedInputManager>,
    input: State<'_, SharedInputManager>,
    delivery: State<'_, SharedControllerDelivery>,
    toggles: InputSourceToggleState,
) -> Result<InputSourceToggleState, String> {
    let sink = input.sink();
    Ok(delivery
        .set_source_toggles_and_cleanup(&unified, sink.as_ref(), toggles)
        .await)
}

#[tauri::command]
async fn auto_connect_known_wireless(
    state: State<'_, SharedConnectionState>,
    wireless: State<'_, SharedWirelessManager>,
) -> Result<WirelessStateInfo, String> {
    let settings = state.get_settings().await;
    wireless
        .auto_connect_known_wireless(&state.adb, &settings)
        .await
}

#[tauri::command]
async fn get_wireless_state(
    wireless: State<'_, SharedWirelessManager>,
) -> Result<WirelessStateInfo, String> {
    Ok(wireless.get_state().await)
}

#[tauri::command]
async fn set_selected_transport(
    wireless: State<'_, SharedWirelessManager>,
    transport: String,
) -> Result<WirelessStateInfo, String> {
    wireless.set_selected_transport(transport).await
}

#[tauri::command]
async fn discover_wireless_mdns(
    state: State<'_, SharedConnectionState>,
    wireless: State<'_, SharedWirelessManager>,
) -> Result<WirelessStateInfo, String> {
    let settings = state.get_settings().await;
    wireless.discover_mdns(&settings).await
}

#[tauri::command]
async fn pair_wireless_device(
    state: State<'_, SharedConnectionState>,
    wireless: State<'_, SharedWirelessManager>,
    host: String,
    port: u16,
    pairing_code: String,
) -> Result<WirelessStateInfo, String> {
    let settings = state.get_settings().await;
    wireless
        .pair_device(&settings, host, port, pairing_code)
        .await
}

#[tauri::command]
async fn connect_wireless_device(
    state: State<'_, SharedConnectionState>,
    wireless: State<'_, SharedWirelessManager>,
    host: String,
    port: u16,
) -> Result<WirelessStateInfo, String> {
    let settings = state.get_settings().await;
    wireless
        .connect_device(&state.adb, &settings, host, port)
        .await
}

#[tauri::command]
async fn bootstrap_legacy_wireless(
    state: State<'_, SharedConnectionState>,
    wireless: State<'_, SharedWirelessManager>,
    usb_serial: String,
    port: u16,
) -> Result<WirelessStateInfo, String> {
    let settings = state.get_settings().await;
    wireless
        .bootstrap_legacy_tcpip(&state.adb, &settings, usb_serial, port)
        .await
}

#[tauri::command]
async fn disconnect_wireless_device(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
    wireless: State<'_, SharedWirelessManager>,
) -> Result<WirelessStateInfo, String> {
    let active_serial = wireless.get_state().await.active_serial;
    if let Some(serial) = active_serial {
        input.stop_if_serial(&serial).await;
        mirror.stop_if_serial(&serial).await;
        let conn_serial = state.get_session_state().await.device_serial;
        if conn_serial.as_deref() == Some(serial.as_str()) {
            let _ = state.disconnect_session().await;
        }
    }
    let settings = state.get_settings().await;
    wireless.disconnect_wireless(&settings).await
}

#[tauri::command]
async fn reconnect_wireless_device(
    state: State<'_, SharedConnectionState>,
    wireless: State<'_, SharedWirelessManager>,
    host: Option<String>,
    port: Option<u16>,
) -> Result<WirelessStateInfo, String> {
    let settings = state.get_settings().await;
    wireless
        .reconnect_wireless(&state.adb, &settings, host, port)
        .await
}

#[tauri::command]
async fn list_known_devices(
    wireless: State<'_, SharedWirelessManager>,
) -> Result<Vec<KnownDevicePreference>, String> {
    wireless.list_known_devices().await
}

#[tauri::command]
async fn forget_known_device(
    wireless: State<'_, SharedWirelessManager>,
    serial: String,
) -> Result<Vec<KnownDevicePreference>, String> {
    wireless.forget_known_device(&serial).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (shared_store, startup_notice) = match InputConfigStore::open_file_with_recovery(&default_sqlite_path()) {
        Ok((store, notice)) => (Arc::new(store), notice),
        Err(err) => (
            Arc::new(InputConfigStore::open_in_memory().expect("in-memory sqlite")),
            Some(format!(
                "Could not open local SQLite storage; running in temporary session mode ({err})."
            )),
        ),
    };
    let shared_state: SharedConnectionState = Arc::new(ConnectionState::with_store(
        SystemCommandRunner,
        Arc::clone(&shared_store),
    ));
    let shared_mirror: SharedMirrorManager = Arc::new(MirrorManager::default());
    let shared_input: SharedInputManager =
        Arc::new(InputCaptureManager::with_store(Arc::clone(&shared_store)));
    let shared_unified_input: SharedUnifiedInputManager =
        Arc::new(UnifiedInputManager::with_store(Arc::clone(&shared_store)));
    let shared_controller_delivery: SharedControllerDelivery =
        Arc::new(ControllerDeliveryEngine::default());
    let shared_wireless: SharedWirelessManager =
        Arc::new(WirelessManager::new(SystemCommandRunner, shared_store));
    let shared_player_coord: SharedPlayerCoordinator =
        Arc::new(tokio::sync::Mutex::new(PlayerIpcCoordinator::default()));

    let mirror_for_setup = Arc::clone(&shared_mirror);
    let input_for_setup = Arc::clone(&shared_input);
    let unified_for_setup = Arc::clone(&shared_unified_input);
    let delivery_for_setup = Arc::clone(&shared_controller_delivery);
    let conn_for_setup = Arc::clone(&shared_state);
    let player_for_win = Arc::clone(&shared_player_coord);
    let mirror_for_exit = Arc::clone(&shared_mirror);
    let input_for_exit = Arc::clone(&shared_input);
    let state_for_exit = Arc::clone(&shared_state);
    let wireless_for_exit = Arc::clone(&shared_wireless);

    let app = tauri::Builder::default()
        .manage(StartupNoticeState(startup_notice))
        .manage(shared_state)
        .manage(shared_mirror)
        .manage(shared_input)
        .manage(shared_unified_input)
        .manage(shared_controller_delivery)
        .manage(shared_wireless)
        .manage(shared_player_coord)
        .on_window_event(move |window, event| {
            if let WindowEvent::Destroyed = event {
                let label = window.label().to_string();
                let app_handle = window.app_handle().clone();
                if label == "player" {
                    let coord_arc = Arc::clone(&player_for_win);
                    tauri::async_runtime::spawn(async move {
                        let session_id = {
                            let mut coord = coord_arc.lock().await;
                            coord.status.window_open = false;
                            coord.status.phase = PlayerLifecyclePhase::Closed;
                            coord.status.fullscreen = false;
                            coord
                                .status
                                .session_id
                                .clone()
                                .unwrap_or_else(|| "none".to_string())
                        };
                        let ev = PlayerToDashboardMessage {
                            version: PLAYER_IPC_PROTOCOL_VERSION,
                            message_id: format!("p2d-{}", uuid::Uuid::new_v4()),
                            session_id,
                            kind: PlayerToDashboardEventKind::PlayerClosed,
                            timestamp_ms: now_ms(),
                            payload: serde_json::json!({ "reason": "window_destroyed" }),
                        };
                        if app_handle.get_webview_window("main").is_some() {
                            let _ = app_handle.emit_to("main", "player://event", &ev);
                        }
                    });
                } else if label == "main" {
                    if let Some(player_win) = app_handle.get_webview_window("player") {
                        let _ = player_win.close();
                    }
                }
            }
        })
        .setup(move |app| {
            if let Ok(res_dir) = app.path().resource_dir() {
                tauri::async_runtime::block_on(mirror_for_setup.set_resource_dir(res_dir.clone()));
                tauri::async_runtime::block_on(input_for_setup.set_resource_dir(res_dir));
            }
            spawn_controller_runtime_loop(
                unified_for_setup,
                delivery_for_setup,
                input_for_setup.sink(),
                conn_for_setup,
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_startup_notice,
            check_environment,
            list_devices,
            install_companion,
            launch_companion,
            begin_usb_connection,
            smart_connect_device,
            begin_direct_connection,
            submit_pairing_code,
            refresh_device_status,
            ping_companion,
            disconnect_session,
            get_session_state,
            get_settings,
            update_settings,
            check_mirror_environment,
            get_mirror_status,
            start_mirroring,
            stop_mirroring,
            open_player_window,
            close_player_window,
            get_player_window_state,
            get_player_manager_status,
            set_player_fullscreen,
            set_player_always_on_top,
            send_dashboard_to_player_command,
            send_player_to_dashboard_event,
            send_android_keyevent,
            save_player_screenshot,
            focus_mirror_window,
            toggle_mirror_fullscreen,
            list_control_profiles,
            create_control_profile,
            save_control_profile,
            delete_control_profile,
            rename_control_profile,
            duplicate_control_profile,
            restore_default_control_profile,
            select_control_profile,
            export_control_profile,
            import_control_profile,
            get_control_status,
            start_control_session,
            stop_control_session,
            set_control_mode,
            dispatch_input_event,
            release_all_inputs,
            inject_direct_touch,
            list_unified_input_devices,
            register_unified_input_device,
            disconnect_unified_input_device,
            update_input_device_preferences,
            list_controller_mappings,
            save_controller_mapping,
            delete_controller_mapping,
            duplicate_controller_mapping,
            rename_controller_mapping,
            export_controller_mapping,
            import_controller_mapping,
            validate_controller_mapping_cmd,
            select_active_controller_mapping,
            get_unified_input_summary,
            get_controller_live_states,
            get_input_source_toggles,
            set_input_source_toggles,
            auto_connect_known_wireless,
            get_wireless_state,
            set_selected_transport,
            discover_wireless_mdns,
            pair_wireless_device,
            connect_wireless_device,
            bootstrap_legacy_wireless,
            disconnect_wireless_device,
            reconnect_wireless_device,
            list_known_devices,
            forget_known_device,
        ])
        .build(tauri::generate_context!())
        .expect("error while building DroidBridge desktop application");

    let exit_cleaned = Arc::new(std::sync::atomic::AtomicBool::new(false));
    app.run(move |_app_handle, event| {
        if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. })
            && !exit_cleaned.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            input_for_exit.stop_blocking_on_exit();
            mirror_for_exit.stop_blocking_on_exit();
            let _ = tauri::async_runtime::block_on(tokio::time::timeout(
                std::time::Duration::from_millis(1200),
                async {
                    let settings = state_for_exit.get_settings().await;
                    let _ = state_for_exit.disconnect_session().await;
                    let _ = wireless_for_exit.disconnect_wireless(&settings).await;
                },
            ));
        }
    });
}
