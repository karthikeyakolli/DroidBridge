use crate::adb::{detect_adb_executable, is_wireless_serial, AdbManager, CommandRunner};
use crate::models::{
    AdbDeviceState, DesktopSettings, MirrorConfig, MirrorEnvironmentStatus, MirrorPhase,
    MirrorSessionInfo, TransportKind,
};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

pub const REQUIRED_SCRCPY_FILES: &[&str] = &[
    "scrcpy.exe",
    "scrcpy-server",
    "SDL3.dll",
    "avcodec-63.dll",
    "avformat-63.dll",
    "avutil-61.dll",
    "swresample-7.dll",
    "libusb-1.0.dll",
    "adb.exe",
    "AdbWinApi.dll",
    "AdbWinUsbApi.dll",
    "LICENSE.txt",
];

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn locate_scrcpy_directory(
    override_path: Option<&str>,
    resource_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(custom) = override_path.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return p.parent().map(Path::to_path_buf);
        }
        if p.is_dir() && p.join("scrcpy.exe").is_file() {
            return Some(p);
        }
        return None;
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(res) = resource_dir {
        candidates.push(res.join("resources").join("scrcpy"));
        candidates.push(res.join("scrcpy"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("scrcpy"));
            candidates.push(dir.join("scrcpy"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("apps/desktop/src-tauri/resources/scrcpy"));
        candidates.push(cwd.join("src-tauri/resources/scrcpy"));
        candidates.push(cwd.join("resources/scrcpy"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("scrcpy"),
    );

    candidates
        .into_iter()
        .find(|dir| dir.join("scrcpy.exe").is_file())
}

pub fn verify_scrcpy_bundle(dir: &Path) -> (Vec<String>, bool) {
    let mut missing = Vec::new();
    for file in REQUIRED_SCRCPY_FILES {
        if !dir.join(file).is_file() {
            missing.push((*file).to_string());
        }
    }
    let license_present = dir.join("LICENSE.txt").is_file();
    (missing, license_present)
}

pub fn validate_mirror_config(config: &MirrorConfig) -> Result<(), String> {
    if config.max_size != 0 && !(480..=4096).contains(&config.max_size) {
        return Err(format!(
            "Invalid resolution `{}`: choose 0 (native) or 480..4096 pixels.",
            config.max_size
        ));
    }
    if !(15..=120).contains(&config.max_fps) {
        return Err(format!(
            "Invalid FPS `{}`: choose between 15 and 120 FPS.",
            config.max_fps
        ));
    }
    let br = config.video_bit_rate.trim();
    let valid_bitrate = br.len() >= 2
        && (br.ends_with('M') || br.ends_with('K'))
        && br[..br.len() - 1].chars().all(|c| c.is_ascii_digit());
    if !valid_bitrate {
        return Err(format!(
            "Invalid video bitrate `{br}`: expected format like `4M`, `8M`, or `2000K`."
        ));
    }
    Ok(())
}

pub fn build_scrcpy_args(serial: &str, config: &MirrorConfig) -> Result<Vec<String>, String> {
    let trimmed_serial = serial.trim();
    if trimmed_serial.is_empty() {
        return Err("No Android device serial selected for mirroring.".to_string());
    }
    if trimmed_serial.starts_with("loopback:") {
        return Err(
            "Mock loopback test mode does not provide a video stream. Connect an authorized Android device over USB."
                .to_string(),
        );
    }
    if trimmed_serial.chars().any(char::is_whitespace) {
        return Err("Invalid device serial containing whitespace.".to_string());
    }

    validate_mirror_config(config)?;

    let mut args = vec![
        "--serial".to_string(),
        trimmed_serial.to_string(),
        "--no-audio".to_string(),
        "--no-control".to_string(),
        "--window-title".to_string(),
        format!("DroidBridge Mirror — {trimmed_serial}"),
        "--max-fps".to_string(),
        config.max_fps.to_string(),
        "--video-bit-rate".to_string(),
        config.video_bit_rate.trim().to_string(),
    ];

    if config.max_size > 0 {
        args.push("--max-size".to_string());
        args.push(config.max_size.to_string());
    }
    if config.fullscreen {
        args.push("--fullscreen".to_string());
    }

    Ok(args)
}

pub fn parse_texture_dimensions(line: &str) -> Option<(u32, u32)> {
    let tex_idx = line.find("Texture")?;
    let after_tex = &line[tex_idx + "Texture".len()..];
    let colon_idx = after_tex.find(':')?;
    let rest = after_tex[colon_idx + 1..].trim();
    let token = rest.split_whitespace().next()?;
    let (w_str, h_str) = token.split_once('x')?;
    let w = w_str.parse::<u32>().ok()?;
    let h = h_str.parse::<u32>().ok()?;
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

pub fn orientation_from_dimensions(width: u32, height: u32) -> &'static str {
    if width > height {
        "landscape"
    } else {
        "portrait"
    }
}

pub fn classify_scrcpy_failure(logs: &[String], exit_code: Option<i32>) -> String {
    let joined = logs.join("\n");
    let lower = joined.to_lowercase();

    if lower.contains("unauthorized") {
        return "Android device is unauthorized. Unlock the phone and accept the \"Allow USB debugging?\" prompt.".to_string();
    }
    if lower.contains("device disconnected") || lower.contains("device not found") || lower.contains("no adb devices") {
        return "Android device disconnected during mirroring. Reconnect the USB cable and verify USB debugging.".to_string();
    }
    if let Some(err_line) = logs.iter().rev().find(|l| l.contains("ERROR:")) {
        return format!("scrcpy engine error: {err_line}");
    }
    match exit_code {
        Some(code) => format!("Mirroring process exited unexpectedly with code {code}."),
        None => "Mirroring process terminated unexpectedly.".to_string(),
    }
}

#[derive(Debug, Clone, Default)]
struct SavedWindowPlacement {
    was_fullscreen: bool,
    style: isize,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

struct MirrorInner {
    session: MirrorSessionInfo,
    child: Option<Child>,
    resource_dir: Option<PathBuf>,
    saved_window: SavedWindowPlacement,
}

pub struct MirrorManager {
    inner: Arc<Mutex<MirrorInner>>,
}

impl Default for MirrorManager {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Drop for MirrorManager {
    fn drop(&mut self) {
        self.stop_blocking_on_exit();
    }
}

impl MirrorManager {
    pub fn new(resource_dir: Option<PathBuf>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(MirrorInner {
                session: MirrorSessionInfo::default(),
                child: None,
                resource_dir,
                saved_window: SavedWindowPlacement::default(),
            })),
        }
    }

    pub async fn set_resource_dir(&self, dir: PathBuf) {
        self.inner.lock().await.resource_dir = Some(dir);
    }

    pub async fn get_status(&self) -> MirrorSessionInfo {
        let mut guard = self.inner.lock().await;
        if let Some(pid) = guard.session.pid {
            if let Some((w, h)) = win32_window::get_client_size_for_pid(pid) {
                guard.session.window_found = true;
                if w > 100 && h > 100 {
                    guard.session.stream_width = Some(w);
                    guard.session.stream_height = Some(h);
                    guard.session.orientation = orientation_from_dimensions(w, h).to_string();
                    if guard.session.phase == MirrorPhase::Starting {
                        guard.session.phase = MirrorPhase::Streaming;
                    }
                }
            } else {
                guard.session.window_found = false;
            }
        }
        guard.session.clone()
    }

    pub async fn check_environment<R: CommandRunner>(
        &self,
        runner: &R,
        settings: &DesktopSettings,
    ) -> MirrorEnvironmentStatus {
        let resource_dir = self.inner.lock().await.resource_dir.clone();
        let Some(dir) = locate_scrcpy_directory(
            settings.scrcpy_path_override.as_deref(),
            resource_dir.as_deref(),
        ) else {
            return MirrorEnvironmentStatus {
                available: false,
                scrcpy_version: None,
                executable_path: None,
                bundle_directory: None,
                missing_dependencies: vec!["scrcpy.exe".to_string()],
                license_present: false,
                error: Some(
                    "Bundled scrcpy distribution was not found. Reinstall DroidBridge or configure scrcpy path."
                        .to_string(),
                ),
            };
        };

        let (missing, license_present) = verify_scrcpy_bundle(&dir);
        let exe_path = dir.join("scrcpy.exe");
        let exe_str = exe_path.to_string_lossy().to_string();

        let version_out = runner.run(&exe_str, &["--version".to_string()]).await;
        let scrcpy_version = match version_out {
            Ok(out) if out.success => out.stdout.lines().next().map(|s| s.trim().to_string()),
            _ => None,
        };

        let available = missing.is_empty() && scrcpy_version.is_some();
        let error = if !missing.is_empty() {
            Some(format!(
                "Missing bundled scrcpy dependencies: {}",
                missing.join(", ")
            ))
        } else if scrcpy_version.is_none() {
            Some("scrcpy.exe failed version verification.".to_string())
        } else {
            None
        };

        MirrorEnvironmentStatus {
            available,
            scrcpy_version,
            executable_path: Some(exe_str),
            bundle_directory: Some(dir.to_string_lossy().to_string()),
            missing_dependencies: missing,
            license_present,
            error,
        }
    }

    pub async fn start_mirroring<R: CommandRunner>(
        &self,
        adb: &AdbManager<R>,
        settings: &DesktopSettings,
        serial: String,
        config: MirrorConfig,
    ) -> Result<MirrorSessionInfo, String> {
        let args = build_scrcpy_args(&serial, &config)?;

        let resource_dir = {
            let guard = self.inner.lock().await;
            if matches!(
                guard.session.phase,
                MirrorPhase::Starting | MirrorPhase::Streaming
            ) {
                let current_serial = guard
                    .session
                    .device_serial
                    .as_deref()
                    .unwrap_or("unknown");
                return Err(format!(
                    "A mirroring session is already active for `{current_serial}`. Stop mirroring first."
                ));
            }
            guard.resource_dir.clone()
        };

        // Pre-flight ADB device check (detects missing, multiple, unauthorized, offline)
        let devices = adb.list_devices(settings).await?;
        let target = devices
            .iter()
            .find(|d| d.serial == serial)
            .ok_or_else(|| {
                if devices.is_empty() {
                    "No Android device detected over USB. Connect an Android device with USB Debugging enabled."
                        .to_string()
                } else {
                    format!("Selected device `{serial}` is no longer connected over ADB.")
                }
            })?;

        if target.state != AdbDeviceState::Device {
            return Err(match target.state {
                AdbDeviceState::Unauthorized => format!(
                    "Device `{serial}` is unauthorized. Unlock your phone and accept the \"Allow USB debugging?\" prompt."
                ),
                AdbDeviceState::Offline => format!(
                    "Device `{serial}` is offline. Reconnect the USB cable or toggle USB Debugging."
                ),
                _ => format!(
                    "Device `{serial}` is in state `{:?}` and cannot mirror.",
                    target.state
                ),
            });
        }

        let scrcpy_dir = locate_scrcpy_directory(
            settings.scrcpy_path_override.as_deref(),
            resource_dir.as_deref(),
        )
        .ok_or_else(|| "Bundled scrcpy engine could not be located.".to_string())?;

        let (missing, _) = verify_scrcpy_bundle(&scrcpy_dir);
        if !missing.is_empty() {
            return Err(format!(
                "Cannot start mirroring; missing scrcpy files: {}",
                missing.join(", ")
            ));
        }

        let adb_exe = detect_adb_executable(settings.adb_path_override.as_deref())
            .unwrap_or_else(|| scrcpy_dir.join("adb.exe"));
        let scrcpy_exe = scrcpy_dir.join("scrcpy.exe");
        let scrcpy_server = scrcpy_dir.join("scrcpy-server");

        let mut cmd = Command::new(&scrcpy_exe);
        cmd.args(&args)
            .current_dir(&scrcpy_dir)
            .env("ADB", &adb_exe)
            .env("SCRCPY_SERVER_PATH", &scrcpy_server)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to launch scrcpy engine: {e}"))?;

        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let transport = if is_wireless_serial(&serial) {
            TransportKind::WifiAdb
        } else {
            TransportKind::UsbAdb
        };

        let started_session = MirrorSessionInfo {
            phase: MirrorPhase::Starting,
            device_serial: Some(serial.clone()),
            transport,
            config: config.clone(),
            pid,
            window_found: false,
            fullscreen: config.fullscreen,
            stream_width: None,
            stream_height: None,
            orientation: "unknown".to_string(),
            started_at_ms: Some(now_ms()),
            last_error: None,
            recent_logs: vec![format!(
                "Starting scrcpy for {serial} (max-size={}, fps={}, bitrate={})",
                config.max_size, config.max_fps, config.video_bit_rate
            )],
        };

        {
            let mut guard = self.inner.lock().await;
            guard.child = Some(child);
            guard.session = started_session.clone();
            guard.saved_window = SavedWindowPlacement {
                was_fullscreen: config.fullscreen,
                ..Default::default()
            };
        }

        if let Some(out) = stdout {
            self.spawn_log_reader(out);
        }
        if let Some(err) = stderr {
            self.spawn_log_reader(err);
        }
        self.spawn_health_monitor(pid);

        Ok(started_session)
    }

    fn spawn_log_reader<T: tokio::io::AsyncRead + Unpin + Send + 'static>(&self, stream: T) {
        let inner = Arc::clone(&self.inner);
        tokio::spawn(async move {
            let mut lines = BufReader::new(stream).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim().to_string();
                if trimmed.is_empty() {
                    continue;
                }
                let mut guard = inner.lock().await;
                if let Some((w, h)) = parse_texture_dimensions(&trimmed) {
                    guard.session.stream_width = Some(w);
                    guard.session.stream_height = Some(h);
                    guard.session.orientation = orientation_from_dimensions(w, h).to_string();
                    if guard.session.phase == MirrorPhase::Starting {
                        guard.session.phase = MirrorPhase::Streaming;
                    }
                }
                guard.session.recent_logs.push(trimmed);
                if guard.session.recent_logs.len() > 40 {
                    let overflow = guard.session.recent_logs.len() - 40;
                    guard.session.recent_logs.drain(0..overflow);
                }
            }
        });
    }

    fn spawn_health_monitor(&self, expected_pid: Option<u32>) {
        let inner = Arc::clone(&self.inner);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;

                let mut guard = inner.lock().await;
                if guard.session.pid != expected_pid {
                    break;
                }

                if let Some(pid) = expected_pid {
                    if let Some((w, h)) = win32_window::get_client_size_for_pid(pid) {
                        guard.session.window_found = true;
                        if w > 100 && h > 100 {
                            guard.session.stream_width = Some(w);
                            guard.session.stream_height = Some(h);
                            guard.session.orientation =
                                orientation_from_dimensions(w, h).to_string();
                            if guard.session.phase == MirrorPhase::Starting {
                                guard.session.phase = MirrorPhase::Streaming;
                            }
                        }
                    } else {
                        guard.session.window_found = false;
                    }
                }

                let exit_status = match guard.child.as_mut() {
                    Some(child) => match child.try_wait() {
                        Ok(Some(status)) => Some(Ok(status)),
                        Ok(None) => None,
                        Err(e) => Some(Err(e.to_string())),
                    },
                    None => break,
                };

                if let Some(result) = exit_status {
                    guard.child = None;
                    let was_stopping = guard.session.phase == MirrorPhase::Stopping;
                    if was_stopping {
                        guard.session = MirrorSessionInfo {
                            config: guard.session.config.clone(),
                            ..Default::default()
                        };
                    } else {
                        match result {
                            Ok(status) if status.success() => {
                                // User closed the managed mirror window cleanly
                                guard.session = MirrorSessionInfo {
                                    config: guard.session.config.clone(),
                                    recent_logs: guard.session.recent_logs.clone(),
                                    ..Default::default()
                                };
                            }
                            Ok(status) => {
                                let msg = classify_scrcpy_failure(
                                    &guard.session.recent_logs,
                                    status.code(),
                                );
                                guard.session.phase = MirrorPhase::Error;
                                guard.session.pid = None;
                                guard.session.window_found = false;
                                guard.session.last_error = Some(msg);
                            }
                            Err(err) => {
                                guard.session.phase = MirrorPhase::Error;
                                guard.session.pid = None;
                                guard.session.window_found = false;
                                guard.session.last_error = Some(err);
                            }
                        }
                    }
                    break;
                }
            }
        });
    }

    pub async fn stop_mirroring(&self) -> Result<MirrorSessionInfo, String> {
        let mut child = {
            let mut guard = self.inner.lock().await;
            let child = guard.child.take();
            if child.is_none() && guard.session.phase == MirrorPhase::Idle {
                return Ok(guard.session.clone());
            }
            guard.session.phase = MirrorPhase::Stopping;
            child
        };

        if let Some(ref mut proc) = child {
            let _ = proc.kill().await;
            let _ = proc.wait().await;
        }

        let mut guard = self.inner.lock().await;
        guard.session = MirrorSessionInfo {
            config: guard.session.config.clone(),
            ..Default::default()
        };
        Ok(guard.session.clone())
    }

    pub async fn stop_if_serial(&self, serial: &str) {
        let should_stop = {
            let guard = self.inner.lock().await;
            guard.session.device_serial.as_deref() == Some(serial)
                && guard.child.is_some()
        };
        if should_stop {
            let _ = self.stop_mirroring().await;
        }
    }

    pub async fn focus_mirror_window(&self) -> Result<(), String> {
        let pid = self
            .inner
            .lock()
            .await
            .session
            .pid
            .ok_or_else(|| "No active mirroring window to focus.".to_string())?;

        if win32_window::focus_window_for_pid(pid) {
            Ok(())
        } else {
            Err("Mirroring window handle is not ready yet.".to_string())
        }
    }

    pub async fn toggle_fullscreen(&self) -> Result<MirrorSessionInfo, String> {
        let mut guard = self.inner.lock().await;
        let pid = guard
            .session
            .pid
            .ok_or_else(|| "Start mirroring before toggling fullscreen.".to_string())?;

        let target_fullscreen = !guard.session.fullscreen;
        let updated = win32_window::set_fullscreen_for_pid(
            pid,
            target_fullscreen,
            &mut guard.saved_window,
        )?;
        guard.session.fullscreen = updated;
        Ok(guard.session.clone())
    }

    /// Synchronous cleanup used when the Tauri application exits.
    pub fn stop_blocking_on_exit(&self) {
        if let Ok(mut guard) = self.inner.try_lock() {
            if let Some(mut child) = guard.child.take() {
                let _ = child.start_kill();
            }
            guard.session.phase = MirrorPhase::Idle;
            guard.session.pid = None;
            guard.session.window_found = false;
        }
    }
}

#[cfg(windows)]
mod win32_window {
    use super::SavedWindowPlacement;
    use std::ffi::c_void;
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
        IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        GWL_STYLE, HWND_TOP, SWP_FRAMECHANGED, SWP_NOOWNERZORDER, SWP_NOZORDER, SW_RESTORE,
        WS_OVERLAPPEDWINDOW, WS_POPUP,
    };

    struct SearchState {
        target_pid: u32,
        found_hwnd: HWND,
        best_area: u64,
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam as *mut SearchState);
        let mut window_pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut window_pid);
        if window_pid == state.target_pid && IsWindowVisible(hwnd) != 0 {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let area = if GetClientRect(hwnd, &mut rect) != 0 {
                let w = (rect.right - rect.left).max(0) as u64;
                let h = (rect.bottom - rect.top).max(0) as u64;
                w * h
            } else {
                0
            };
            if state.found_hwnd.is_null() || area > state.best_area {
                state.found_hwnd = hwnd;
                state.best_area = area;
            }
        }
        1
    }

    pub fn find_window_for_pid(pid: u32) -> Option<isize> {
        let mut state = SearchState {
            target_pid: pid,
            found_hwnd: std::ptr::null_mut(),
            best_area: 0,
        };
        unsafe {
            EnumWindows(
                Some(enum_windows_proc),
                (&mut state as *mut SearchState) as LPARAM,
            );
        }
        if state.found_hwnd.is_null() {
            None
        } else {
            Some(state.found_hwnd as isize)
        }
    }

    pub fn get_client_size_for_pid(pid: u32) -> Option<(u32, u32)> {
        let raw = find_window_for_pid(pid)?;
        let hwnd = raw as HWND;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            if GetClientRect(hwnd, &mut rect) != 0 {
                let w = (rect.right - rect.left).max(0) as u32;
                let h = (rect.bottom - rect.top).max(0) as u32;
                Some((w, h))
            } else {
                Some((0, 0))
            }
        }
    }

    pub fn focus_window_for_pid(pid: u32) -> bool {
        let Some(raw) = find_window_for_pid(pid) else {
            return false;
        };
        let hwnd = raw as HWND;
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
        true
    }

    pub fn set_fullscreen_for_pid(
        pid: u32,
        enable: bool,
        saved: &mut SavedWindowPlacement,
    ) -> Result<bool, String> {
        let raw = find_window_for_pid(pid)
            .ok_or_else(|| "Mirroring window is not visible yet.".to_string())?;
        let hwnd = raw as HWND;

        unsafe {
            if enable {
                let mut rect = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut rect);
                let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                saved.style = style;
                saved.left = rect.left;
                saved.top = rect.top;
                saved.width = rect.right - rect.left;
                saved.height = rect.bottom - rect.top;
                saved.was_fullscreen = true;

                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi: MONITORINFO = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(monitor, &mut mi) != 0 {
                    let new_style = (style & !(WS_OVERLAPPEDWINDOW as isize)) | (WS_POPUP as isize);
                    SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
                    SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        mi.rcMonitor.left,
                        mi.rcMonitor.top,
                        mi.rcMonitor.right - mi.rcMonitor.left,
                        mi.rcMonitor.bottom - mi.rcMonitor.top,
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                    );
                }
                SetForegroundWindow(hwnd);
                Ok(true)
            } else {
                let restore_style = if saved.style != 0 {
                    saved.style
                } else {
                    WS_OVERLAPPEDWINDOW as isize
                };
                SetWindowLongPtrW(hwnd, GWL_STYLE, restore_style);
                let w = if saved.width > 100 { saved.width } else { 540 };
                let h = if saved.height > 100 { saved.height } else { 960 };
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut::<c_void>() as HWND,
                    saved.left,
                    saved.top,
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
                saved.was_fullscreen = false;
                Ok(false)
            }
        }
    }
}

#[cfg(not(windows))]
mod win32_window {
    use super::SavedWindowPlacement;
    pub fn find_window_for_pid(_pid: u32) -> Option<isize> {
        None
    }
    pub fn get_client_size_for_pid(_pid: u32) -> Option<(u32, u32)> {
        None
    }
    pub fn focus_window_for_pid(_pid: u32) -> bool {
        false
    }
    pub fn set_fullscreen_for_pid(
        _pid: u32,
        enable: bool,
        _saved: &mut SavedWindowPlacement,
    ) -> Result<bool, String> {
        Ok(enable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::{CommandOutput, SystemCommandRunner};
    use std::future::Future;
    use std::pin::Pin;

    struct FakeRunner;
    impl CommandRunner for FakeRunner {
        fn run<'a>(
            &'a self,
            _program: &'a str,
            _args: &'a [String],
        ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
            Box::pin(async move {
                Ok(CommandOutput {
                    success: true,
                    stdout: "scrcpy 5.0.1 <https://github.com/Genymobile/scrcpy>\n".to_string(),
                    stderr: String::new(),
                })
            })
        }
    }

    #[test]
    fn builds_safe_scrcpy_argument_array_with_conservative_defaults() {
        let args = build_scrcpy_args("RF8M90ABCDE", &MirrorConfig::default()).unwrap();
        assert_eq!(
            args,
            vec![
                "--serial",
                "RF8M90ABCDE",
                "--no-audio",
                "--no-control",
                "--window-title",
                "DroidBridge Mirror — RF8M90ABCDE",
                "--max-fps",
                "30",
                "--video-bit-rate",
                "4M",
                "--max-size",
                "1280",
            ]
        );
    }

    #[test]
    fn rejects_mock_loopback_and_invalid_mirror_configs() {
        let err = build_scrcpy_args("loopback:38271", &MirrorConfig::default()).unwrap_err();
        assert!(err.contains("Mock loopback"));

        let bad_fps = MirrorConfig {
            max_fps: 240,
            ..Default::default()
        };
        assert!(build_scrcpy_args("ABC123", &bad_fps).is_err());

        let bad_bitrate = MirrorConfig {
            video_bit_rate: "4M; rm -rf".to_string(),
            ..Default::default()
        };
        assert!(build_scrcpy_args("ABC123", &bad_bitrate).is_err());
    }

    #[test]
    fn parses_texture_dimensions_and_orientation() {
        let portrait = "INFO: Texture: 720x1600";
        assert_eq!(parse_texture_dimensions(portrait), Some((720, 1600)));
        assert_eq!(orientation_from_dimensions(720, 1600), "portrait");

        let d3d11va = "INFO: Texture (D3D11VA): 576x1280";
        assert_eq!(parse_texture_dimensions(d3d11va), Some((576, 1280)));
        assert_eq!(orientation_from_dimensions(576, 1280), "portrait");

        let landscape = "INFO: Texture (D3D11VA): 1280x576";
        assert_eq!(parse_texture_dimensions(landscape), Some((1280, 576)));
        assert_eq!(orientation_from_dimensions(1280, 576), "landscape");
    }

    #[test]
    fn classifies_scrcpy_disconnect_and_unauthorized_failures() {
        let unauth = vec!["ERROR: Device is unauthorized".to_string()];
        assert!(classify_scrcpy_failure(&unauth, Some(1)).contains("unauthorized"));

        let disconn = vec!["WARN: Device disconnected".to_string()];
        assert!(classify_scrcpy_failure(&disconn, Some(0)).contains("disconnected"));
    }

    #[tokio::test]
    async fn verifies_bundled_scrcpy_v5_0_1_distribution() {
        let manager = MirrorManager::default();
        let status = manager
            .check_environment(&FakeRunner, &DesktopSettings::default())
            .await;
        assert!(
            status.available,
            "bundled scrcpy should be verified: {:?}",
            status
        );
        assert!(status.license_present);
        assert!(status.missing_dependencies.is_empty());
        assert!(status.scrcpy_version.unwrap().contains("5.0.1"));
    }

    #[tokio::test]
    async fn prevents_duplicate_mirroring_sessions_and_cleans_up_on_stop() {
        let manager = MirrorManager::default();

        // Spawn a benign long-lived process (ping localhost) as a stand-in child to test lifecycle guards
        let child = Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        let pid = child.id();

        {
            let mut guard = manager.inner.lock().await;
            guard.child = Some(child);
            guard.session.phase = MirrorPhase::Streaming;
            guard.session.device_serial = Some("DEV1".to_string());
            guard.session.pid = pid;
        }

        // Attempt to start a second mirroring session must fail cleanly
        let adb = AdbManager::new(SystemCommandRunner);
        let dup = manager
            .start_mirroring(
                &adb,
                &DesktopSettings::default(),
                "DEV2".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(dup.contains("already active"));

        // Stop cleans up process and resets state to Idle
        let stopped = manager.stop_mirroring().await.unwrap();
        assert_eq!(stopped.phase, MirrorPhase::Idle);
        assert!(stopped.pid.is_none());
    }

    struct StaticAdbRunner {
        devices_stdout: String,
    }

    impl CommandRunner for StaticAdbRunner {
        fn run<'a>(
            &'a self,
            _program: &'a str,
            args: &'a [String],
        ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
            let stdout = if args.first().map(|s| s.as_str()) == Some("devices") {
                self.devices_stdout.clone()
            } else {
                String::new()
            };
            Box::pin(async move {
                Ok(CommandOutput {
                    success: true,
                    stdout,
                    stderr: String::new(),
                })
            })
        }
    }

    #[tokio::test]
    async fn handles_no_device_unauthorized_and_missing_multi_device_selection() {
        let manager = MirrorManager::default();
        let temp_dir = std::env::temp_dir().join("droidbridge_mirror_adb_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let dummy_adb = temp_dir.join("adb.exe");
        std::fs::write(&dummy_adb, b"").unwrap();
        let settings = DesktopSettings {
            adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
            ..Default::default()
        };

        // 1. No Android device connected
        let empty_adb = AdbManager::new(StaticAdbRunner {
            devices_stdout: "List of devices attached\n\n".to_string(),
        });
        let err_none = manager
            .start_mirroring(
                &empty_adb,
                &settings,
                "SER1".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(err_none.contains("No Android device detected"));

        // 2. Unauthorized device + multiple devices connected
        let multi_adb = AdbManager::new(StaticAdbRunner {
            devices_stdout: "\
List of devices attached
SER_UNAUTH             unauthorized transport_id:1
SER_OK                 device model:Pixel_8 transport_id:2
"
            .to_string(),
        });
        let err_unauth = manager
            .start_mirroring(
                &multi_adb,
                &settings,
                "SER_UNAUTH".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(err_unauth.contains("unauthorized"));

        let err_missing = manager
            .start_mirroring(
                &multi_adb,
                &settings,
                "SER_MISSING".to_string(),
                MirrorConfig::default(),
            )
            .await
            .unwrap_err();
        assert!(err_missing.contains("no longer connected"));

        let _ = std::fs::remove_file(&dummy_adb);
    }

    #[tokio::test]
    async fn exit_cleanup_and_stop_if_serial_terminate_child() {
        let manager = MirrorManager::default();
        let child = Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        {
            let mut guard = manager.inner.lock().await;
            guard.child = Some(child);
            guard.session.phase = MirrorPhase::Streaming;
            guard.session.device_serial = Some("DEV_TARGET".to_string());
        }

        // Different serial must NOT stop this session
        manager.stop_if_serial("DEV_OTHER").await;
        assert_eq!(manager.get_status().await.phase, MirrorPhase::Streaming);

        // Matching serial stops cleanly
        manager.stop_if_serial("DEV_TARGET").await;
        assert_eq!(manager.get_status().await.phase, MirrorPhase::Idle);

        // Blocking exit cleanup also clears active child
        let child2 = Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .unwrap();
        {
            let mut guard = manager.inner.lock().await;
            guard.child = Some(child2);
            guard.session.phase = MirrorPhase::Streaming;
            guard.session.pid = Some(999999);
        }
        manager.stop_blocking_on_exit();
        assert_eq!(manager.get_status().await.phase, MirrorPhase::Idle);
        assert!(manager.get_status().await.pid.is_none());
    }

    #[tokio::test]
    #[ignore = "Requires a live ADB-authorized Android device or emulator"]
    async fn live_adb_streaming_orientation_fullscreen_and_disconnect() {
        use crate::adb::SystemCommandRunner;

        let adb = AdbManager::new(SystemCommandRunner);
        let settings = DesktopSettings::default();
        let devices = adb.list_devices(&settings).await.expect("adb devices");
        let target = devices
            .into_iter()
            .find(|d| d.state == AdbDeviceState::Device)
            .expect("no authorized ADB device/emulator attached");

        let manager = MirrorManager::default();
        let started = manager
            .start_mirroring(
                &adb,
                &settings,
                target.serial.clone(),
                MirrorConfig {
                    max_size: 1280,
                    max_fps: 30,
                    video_bit_rate: "4M".to_string(),
                    fullscreen: false,
                },
            )
            .await
            .expect("start_mirroring should succeed");
        assert!(started.pid.is_some());

        // Wait for live video stream & Win32 HWND
        let mut live = manager.get_status().await;
        for _ in 0..40 {
            if live.phase == MirrorPhase::Streaming
                && live.window_found
                && live.stream_width.is_some()
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            live = manager.get_status().await;
        }
        assert_eq!(live.phase, MirrorPhase::Streaming, "logs: {:?}", live.recent_logs);
        assert!(live.window_found, "expected Win32 HWND for scrcpy");
        let w1 = live.stream_width.expect("stream width");
        let h1 = live.stream_height.expect("stream height");
        println!("LIVE STREAM PORTRAIT: {}x{} ({})", w1, h1, live.orientation);

        // Toggle fullscreen via Win32 HWND
        let fs_on = manager.toggle_fullscreen().await.expect("fullscreen on");
        assert!(fs_on.fullscreen);
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let fs_off = manager.toggle_fullscreen().await.expect("fullscreen off");
        assert!(!fs_off.fullscreen);

        // Open Settings (supports landscape rotation) and rotate Android screen to landscape
        let adb_exe = detect_adb_executable(None).expect("adb.exe");
        let adb_str = adb_exe.to_string_lossy().to_string();
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "am".to_string(),
                    "start".to_string(),
                    "-a".to_string(),
                    "android.settings.SETTINGS".to_string(),
                ],
            )
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "accelerometer_rotation".to_string(),
                    "0".to_string(),
                ],
            )
            .await;
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "user_rotation".to_string(),
                    "1".to_string(),
                ],
            )
            .await;

        let mut rotated = manager.get_status().await;
        for _ in 0..25 {
            if rotated.orientation == "landscape" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            rotated = manager.get_status().await;
        }
        println!(
            "LIVE STREAM ROTATED: {:?}x{:?} ({})",
            rotated.stream_width, rotated.stream_height, rotated.orientation
        );
        assert_eq!(rotated.orientation, "landscape");

        // Restore portrait rotation
        let _ = SystemCommandRunner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    target.serial.clone(),
                    "shell".to_string(),
                    "settings".to_string(),
                    "put".to_string(),
                    "system".to_string(),
                    "user_rotation".to_string(),
                    "0".to_string(),
                ],
            )
            .await;

        // Manual stop
        let stopped = manager.stop_mirroring().await.expect("stop_mirroring");
        assert_eq!(stopped.phase, MirrorPhase::Idle);

        // Reconnect with different resolution & FPS settings (720p, 60 FPS)
        let restarted = manager
            .start_mirroring(
                &adb,
                &settings,
                target.serial.clone(),
                MirrorConfig {
                    max_size: 720,
                    max_fps: 60,
                    video_bit_rate: "2M".to_string(),
                    fullscreen: false,
                },
            )
            .await
            .expect("restart mirroring");
        assert!(restarted.pid.is_some());

        let mut live2 = manager.get_status().await;
        for _ in 0..40 {
            if live2.phase == MirrorPhase::Streaming && live2.stream_width.is_some() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            live2 = manager.get_status().await;
        }
        assert_eq!(live2.phase, MirrorPhase::Streaming);
        let max_dim = live2.stream_width.unwrap().max(live2.stream_height.unwrap());
        println!(
            "LIVE STREAM 720p/60FPS: {:?}x{:?}",
            live2.stream_width, live2.stream_height
        );
        assert!(max_dim > 100);

        let _ = manager.stop_mirroring().await;
    }
}
