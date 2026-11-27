pub mod adb;
pub mod bridge_client;
pub mod connection_manager;
pub mod input;
pub mod mirror_manager;
pub mod models;
pub mod video_decoder;
pub mod wireless_manager;

use crate::adb::{detect_bundled_apk, SystemCommandRunner};
use crate::connection_manager::{ConnectionState, SharedConnectionState};
use crate::input::capture_manager::InputCaptureManager;
use crate::input::config_store::{default_sqlite_path, InputConfigStore};
use crate::input::models::{
    ControlMode, ControlProfile, ControlSessionStatus, InputTriggerKind,
};
use crate::mirror_manager::MirrorManager;
use crate::models::{
    AdbDevice, AdbEnvironmentStatus, ConnectionSessionInfo, DesktopSettings, KnownDevicePreference,
    MirrorConfig, MirrorEnvironmentStatus, MirrorPhase, MirrorSessionInfo, WirelessStateInfo,
};
use crate::wireless_manager::WirelessManager;
use droidbridge_protocol::DeviceStatusPayload;
use std::sync::Arc;
use tauri::{Manager, RunEvent, State};

pub type SharedMirrorManager = Arc<MirrorManager>;
pub type SharedInputManager = Arc<InputCaptureManager>;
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
) -> Result<MirrorSessionInfo, String> {
    Ok(mirror.get_status().await)
}

#[tauri::command]
async fn start_mirroring(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
    serial: String,
    config: MirrorConfig,
) -> Result<MirrorSessionInfo, String> {
    let settings = state.get_settings().await;
    let started = mirror
        .start_mirroring(&state.adb, &settings, serial, config)
        .await?;
    sync_companion_flags(&state, &mirror, &input).await;
    Ok(started)
}

#[tauri::command]
async fn stop_mirroring(
    state: State<'_, SharedConnectionState>,
    mirror: State<'_, SharedMirrorManager>,
    input: State<'_, SharedInputManager>,
) -> Result<MirrorSessionInfo, String> {
    input.release_all_inputs().await;
    let stopped = mirror.stop_mirroring().await?;
    sync_companion_flags(&state, &mirror, &input).await;
    Ok(stopped)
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
    let shared_wireless: SharedWirelessManager =
        Arc::new(WirelessManager::new(SystemCommandRunner, shared_store));

    let mirror_for_setup = Arc::clone(&shared_mirror);
    let input_for_setup = Arc::clone(&shared_input);
    let mirror_for_exit = Arc::clone(&shared_mirror);
    let input_for_exit = Arc::clone(&shared_input);
    let state_for_exit = Arc::clone(&shared_state);
    let wireless_for_exit = Arc::clone(&shared_wireless);

    let app = tauri::Builder::default()
        .manage(StartupNoticeState(startup_notice))
        .manage(shared_state)
        .manage(shared_mirror)
        .manage(shared_input)
        .manage(shared_wireless)
        .setup(move |app| {
            if let Ok(res_dir) = app.path().resource_dir() {
                tauri::async_runtime::block_on(mirror_for_setup.set_resource_dir(res_dir.clone()));
                tauri::async_runtime::block_on(input_for_setup.set_resource_dir(res_dir));
            }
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
