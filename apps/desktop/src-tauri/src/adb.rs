use crate::models::{AdbDevice, AdbDeviceState, AdbEnvironmentStatus, DesktopSettings};
use droidbridge_protocol::{COMPANION_MAIN_ACTIVITY, COMPANION_PACKAGE_ID};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait CommandRunner: Send + Sync {
    fn run<'a>(
        &'a self,
        program: &'a str,
        args: &'a [String],
    ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>>;
}

#[derive(Debug, Default)]
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run<'a>(
        &'a self,
        program: &'a str,
        args: &'a [String],
    ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
        Box::pin(async move {
            let mut cmd = Command::new(program);
            cmd.args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            #[cfg(windows)]
            {
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            let output = cmd
                .output()
                .await
                .map_err(|e| format!("Failed to execute `{program}`: {e}"))?;

            Ok(CommandOutput {
                success: output.status.success(),
                stdout: String::from_utf8_lossy(&output.stdout).to_string(),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            })
        })
    }
}

pub fn default_install_guidance() -> Vec<String> {
    vec![
        "Install Android SDK Platform-Tools (adb.exe) via Android Studio SDK Manager or developer.android.com/tools/releases/platform-tools.".to_string(),
        "Add `%LOCALAPPDATA%\\Android\\Sdk\\platform-tools` to your Windows PATH, or set the ADB Executable Override path in DroidBridge Settings.".to_string(),
        "Enable Developer Options and USB Debugging on your Android device before connecting over USB.".to_string(),
    ]
}

pub fn is_wireless_serial(serial: &str) -> bool {
    let trimmed = serial.trim();
    trimmed.contains("_adb-tls-connect._tcp")
        || (trimmed.contains(':') && !trimmed.starts_with("loopback:") && !trimmed.starts_with("emulator-"))
}

pub fn detect_adb_executable(override_path: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = override_path.filter(|s| !s.trim().is_empty()) {
        let candidate = PathBuf::from(custom.trim());
        if candidate.is_file() {
            return Some(candidate);
        }
        return None;
    }

    // Prefer our pinned bundled ADB (37.0.1 with wireless pair/mdns support) as the single
    // authoritative ADB executable across desktop, companion, scrcpy mirroring, and control.
    let mut authoritative_candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            authoritative_candidates.push(dir.join("resources").join("scrcpy").join("adb.exe"));
            authoritative_candidates.push(dir.join("scrcpy").join("adb.exe"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        authoritative_candidates.push(cwd.join("apps/desktop/src-tauri/resources/scrcpy/adb.exe"));
        authoritative_candidates.push(cwd.join("src-tauri/resources/scrcpy/adb.exe"));
        authoritative_candidates.push(cwd.join("resources/scrcpy/adb.exe"));
    }
    authoritative_candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("scrcpy")
            .join("adb.exe"),
    );

    if let Some(bundled) = authoritative_candidates.into_iter().find(|p| p.is_file()) {
        return Some(bundled);
    }

    if let Ok(path_var) = std::env::var("PATH") {
        let exe_name = if cfg!(windows) { "adb.exe" } else { "adb" };
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let mut sdk_candidates: Vec<PathBuf> = Vec::new();
    for env_key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(val) = std::env::var(env_key) {
            sdk_candidates.push(PathBuf::from(val).join("platform-tools").join("adb.exe"));
        }
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        sdk_candidates.push(
            PathBuf::from(local_app_data)
                .join("Android")
                .join("Sdk")
                .join("platform-tools")
                .join("adb.exe"),
        );
    }
    sdk_candidates.push(PathBuf::from(r"C:\Android\Sdk\platform-tools\adb.exe"));

    sdk_candidates.into_iter().find(|p| p.is_file())
}

pub fn detect_bundled_apk(override_path: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = override_path.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return Some(p);
        }
        return None;
    }

    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("android").join("droidbridge-mobile.apk"));
            candidates.push(dir.join("resources").join("droidbridge-mobile.apk"));
            candidates.push(dir.join("droidbridge-mobile.apk"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("apps/desktop/src-tauri/resources/android/droidbridge-mobile.apk"));
        candidates.push(cwd.join("apps/android/app/build/outputs/apk/release/app-release.apk"));
        candidates.push(cwd.join("../android/app/build/outputs/apk/release/app-release.apk"));
        candidates.push(cwd.join("../../android/app/build/outputs/apk/release/app-release.apk"));
        candidates.push(cwd.join("apps/android/app/build/outputs/apk/debug/app-debug.apk"));
        candidates.push(cwd.join("../android/app/build/outputs/apk/debug/app-debug.apk"));
        candidates.push(cwd.join("../../android/app/build/outputs/apk/debug/app-debug.apk"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("android")
            .join("droidbridge-mobile.apk"),
    );

    candidates.into_iter().find(|p| p.is_file())
}

pub fn parse_adb_devices_output(stdout: &str) -> Vec<AdbDevice> {
    let mut devices = Vec::new();
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("List of devices attached") || line.starts_with('*') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let serial = parts[0].to_string();
        let state = match parts[1] {
            "device" => AdbDeviceState::Device,
            "unauthorized" => AdbDeviceState::Unauthorized,
            "offline" => AdbDeviceState::Offline,
            "bootloader" => AdbDeviceState::Bootloader,
            "recovery" => AdbDeviceState::Recovery,
            _ => AdbDeviceState::Unknown,
        };

        let mut model = None;
        let mut product = None;
        let mut device_name = None;
        let mut transport_id = None;

        for token in &parts[2..] {
            if let Some((k, v)) = token.split_once(':') {
                match k {
                    "model" => model = Some(v.replace('_', " ")),
                    "product" => product = Some(v.to_string()),
                    "device" => device_name = Some(v.to_string()),
                    "transport_id" => transport_id = Some(v.to_string()),
                    _ => {}
                }
            }
        }

        devices.push(AdbDevice {
            serial,
            state,
            model,
            product,
            device_name,
            transport_id,
            companion_installed: false,
            companion_version: None,
        });
    }
    devices
}

pub fn parse_version_name(dumpsys_output: &str) -> Option<String> {
    for line in dumpsys_output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("versionName=") {
            let val = rest.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

pub struct AdbManager<R: CommandRunner> {
    runner: R,
}

impl<R: CommandRunner> AdbManager<R> {
    pub fn new(runner: R) -> Self {
        Self { runner }
    }

    pub async fn check_environment(&self, settings: &DesktopSettings) -> AdbEnvironmentStatus {
        let apk = detect_bundled_apk(settings.companion_apk_path_override.as_deref());
        let bundled_apk_exists = apk.as_ref().is_some_and(|p| p.is_file());
        let bundled_apk_path = apk.map(|p| p.to_string_lossy().to_string());

        let Some(adb_path) = detect_adb_executable(settings.adb_path_override.as_deref()) else {
            return AdbEnvironmentStatus {
                available: false,
                executable_path: None,
                version: None,
                bundled_apk_path,
                bundled_apk_exists,
                error: Some(
                    "ADB executable was not found in PATH or standard Android SDK locations."
                        .to_string(),
                ),
                install_guidance: default_install_guidance(),
            };
        };

        let adb_str = adb_path.to_string_lossy().to_string();
        let args = vec!["version".to_string()];
        match self.runner.run(&adb_str, &args).await {
            Ok(out) if out.success => {
                let first_line = out.stdout.lines().next().map(|s| s.trim().to_string());
                AdbEnvironmentStatus {
                    available: true,
                    executable_path: Some(adb_str),
                    version: first_line,
                    bundled_apk_path,
                    bundled_apk_exists,
                    error: None,
                    install_guidance: Vec::new(),
                }
            }
            Ok(out) => AdbEnvironmentStatus {
                available: false,
                executable_path: Some(adb_str),
                version: None,
                bundled_apk_path,
                bundled_apk_exists,
                error: Some(format!("ADB returned an error: {}", out.stderr.trim())),
                install_guidance: default_install_guidance(),
            },
            Err(err) => AdbEnvironmentStatus {
                available: false,
                executable_path: Some(adb_str),
                version: None,
                bundled_apk_path,
                bundled_apk_exists,
                error: Some(err),
                install_guidance: default_install_guidance(),
            },
        }
    }

    fn require_adb_path(&self, settings: &DesktopSettings) -> Result<String, String> {
        detect_adb_executable(settings.adb_path_override.as_deref())
            .map(|p| p.to_string_lossy().to_string())
            .ok_or_else(|| {
                "ADB executable not found. Configure Android SDK Platform-Tools or set the ADB path in Settings."
                    .to_string()
            })
    }

    pub async fn list_devices(&self, settings: &DesktopSettings) -> Result<Vec<AdbDevice>, String> {
        let adb = self.require_adb_path(settings)?;
        let out = self
            .runner
            .run(&adb, &["devices".to_string(), "-l".to_string()])
            .await?;
        if !out.success {
            return Err(format!("adb devices failed: {}", out.stderr.trim()));
        }

        let mut devices = parse_adb_devices_output(&out.stdout);
        for dev in &mut devices {
            if dev.state == AdbDeviceState::Device {
                let (installed, version) = self.query_companion_status(&adb, &dev.serial).await;
                dev.companion_installed = installed;
                dev.companion_version = version;
            }
        }
        Ok(devices)
    }

    async fn query_companion_status(&self, adb: &str, serial: &str) -> (bool, Option<String>) {
        let shell_cmd = format!(
            "pm path {COMPANION_PACKAGE_ID} && dumpsys package {COMPANION_PACKAGE_ID}"
        );
        let args = vec![
            "-s".to_string(),
            serial.to_string(),
            "shell".to_string(),
            shell_cmd,
        ];
        let Ok(out) = self.runner.run(adb, &args).await else {
            return (false, None);
        };
        if !out.success || !out.stdout.contains("package:") {
            return (false, None);
        }
        (true, parse_version_name(&out.stdout))
    }

    pub async fn install_companion(
        &self,
        settings: &DesktopSettings,
        serial: &str,
        apk_path: &Path,
    ) -> Result<String, String> {
        if !apk_path.is_file() {
            return Err(format!(
                "Companion APK not found at `{}`. Build the Android debug APK first.",
                apk_path.display()
            ));
        }
        let adb = self.require_adb_path(settings)?;
        let args = vec![
            "-s".to_string(),
            serial.to_string(),
            "install".to_string(),
            "-r".to_string(),
            apk_path.to_string_lossy().to_string(),
        ];
        let out = self.runner.run(&adb, &args).await?;
        if !out.success || !out.stdout.contains("Success") {
            let reason = if out.stderr.trim().is_empty() {
                out.stdout.trim()
            } else {
                out.stderr.trim()
            };
            return Err(format!("APK installation failed: {reason}"));
        }
        Ok(format!(
            "Installed DroidBridge Mobile on device {serial}."
        ))
    }

    pub async fn launch_companion(
        &self,
        settings: &DesktopSettings,
        serial: &str,
    ) -> Result<String, String> {
        self.launch_companion_with_options(settings, serial, false).await
    }

    pub async fn launch_companion_with_options(
        &self,
        settings: &DesktopSettings,
        serial: &str,
        auto_start: bool,
    ) -> Result<String, String> {
        let adb = self.require_adb_path(settings)?;
        let component = format!("{COMPANION_PACKAGE_ID}/{COMPANION_MAIN_ACTIVITY}");
        let mut args = vec![
            "-s".to_string(),
            serial.to_string(),
            "shell".to_string(),
            "am".to_string(),
            "start".to_string(),
            "-n".to_string(),
            component,
        ];
        if auto_start {
            args.push("--ez".to_string());
            args.push("auto_start".to_string());
            args.push("true".to_string());
        }
        let out = self.runner.run(&adb, &args).await?;
        if !out.success || out.stderr.contains("Error") || out.stdout.contains("Error") {
            let reason = if out.stderr.trim().is_empty() {
                out.stdout.trim()
            } else {
                out.stderr.trim()
            };
            return Err(format!("Failed to launch DroidBridge Mobile: {reason}"));
        }
        Ok(format!("Launched DroidBridge Mobile on {serial}."))
    }

    pub async fn wake_screen(
        &self,
        settings: &DesktopSettings,
        serial: &str,
    ) -> Result<(), String> {
        let adb = self.require_adb_path(settings)?;
        let _ = self
            .runner
            .run(
                &adb,
                &[
                    "-s".to_string(),
                    serial.to_string(),
                    "shell".to_string(),
                    "input".to_string(),
                    "keyevent".to_string(),
                    "224".to_string(),
                ],
            )
            .await?;
        Ok(())
    }

    pub async fn forward_port(
        &self,
        settings: &DesktopSettings,
        serial: &str,
        local_port: u16,
        remote_port: u16,
    ) -> Result<(), String> {
        let adb = self.require_adb_path(settings)?;
        let args = vec![
            "-s".to_string(),
            serial.to_string(),
            "forward".to_string(),
            format!("tcp:{local_port}"),
            format!("tcp:{remote_port}"),
        ];
        let out = self.runner.run(&adb, &args).await?;
        if !out.success {
            return Err(format!(
                "ADB port forwarding failed: {}",
                out.stderr.trim()
            ));
        }
        Ok(())
    }

    pub async fn remove_forward(
        &self,
        settings: &DesktopSettings,
        serial: &str,
        local_port: u16,
    ) -> Result<(), String> {
        let adb = self.require_adb_path(settings)?;
        let args = vec![
            "-s".to_string(),
            serial.to_string(),
            "forward".to_string(),
            "--remove".to_string(),
            format!("tcp:{local_port}"),
        ];
        let out = self.runner.run(&adb, &args).await?;
        if !out.success {
            return Err(format!(
                "Failed to remove ADB forward tcp:{local_port}: {}",
                out.stderr.trim()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct RecordedCommandRunner {
        calls: Arc<Mutex<Vec<(String, Vec<String>)>>>,
        responses: Arc<Mutex<Vec<CommandOutput>>>,
    }

    impl RecordedCommandRunner {
        fn with_responses(responses: Vec<CommandOutput>) -> Self {
            Self {
                calls: Arc::new(Mutex::new(Vec::new())),
                responses: Arc::new(Mutex::new(responses)),
            }
        }
    }

    impl CommandRunner for RecordedCommandRunner {
        fn run<'a>(
            &'a self,
            program: &'a str,
            args: &'a [String],
        ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
            let program = program.to_string();
            let args = args.to_vec();
            Box::pin(async move {
                self.calls.lock().unwrap().push((program, args));
                let mut guard = self.responses.lock().unwrap();
                if guard.is_empty() {
                    Ok(CommandOutput {
                        success: true,
                        stdout: String::new(),
                        stderr: String::new(),
                    })
                } else {
                    Ok(guard.remove(0))
                }
            })
        }
    }

    #[test]
    fn parses_multiple_devices_including_unauthorized_and_offline() {
        let sample = "\
List of devices attached
RF8M90ABCDE            device product:o1q model:SM_G991B device:o1s transport_id:2
emulator-5554          unauthorized transport_id:4
192.168.1.50:5555      offline product:sdk model:Pixel_8 transport_id:5
";
        let parsed = parse_adb_devices_output(sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].serial, "RF8M90ABCDE");
        assert_eq!(parsed[0].state, AdbDeviceState::Device);
        assert_eq!(parsed[0].model.as_deref(), Some("SM G991B"));
        assert_eq!(parsed[0].transport_id.as_deref(), Some("2"));

        assert_eq!(parsed[1].serial, "emulator-5554");
        assert_eq!(parsed[1].state, AdbDeviceState::Unauthorized);

        assert_eq!(parsed[2].state, AdbDeviceState::Offline);
    }

    #[test]
    fn parses_package_version_name() {
        let dump = "  Package [com.droidbridge.mobile] (1234):\n    versionCode=1 minSdk=26\n    versionName=0.1.0\n";
        assert_eq!(parse_version_name(dump).as_deref(), Some("0.1.0"));
    }

    #[tokio::test]
    async fn forward_and_remove_use_argument_arrays() {
        let runner = RecordedCommandRunner::with_responses(vec![
            CommandOutput {
                success: true,
                stdout: "38271\n".to_string(),
                stderr: String::new(),
            },
            CommandOutput {
                success: true,
                stdout: String::new(),
                stderr: String::new(),
            },
        ]);

        // Create a temporary dummy file to act as an adb executable override
        let temp_dir = std::env::temp_dir().join("droidbridge_adb_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let dummy_adb = temp_dir.join("adb.exe");
        std::fs::write(&dummy_adb, b"").unwrap();

        let settings = DesktopSettings {
            adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
            ..Default::default()
        };

        let mgr = AdbManager::new(runner.clone());
        mgr.forward_port(&settings, "SERIAL123", 38271, 38271)
            .await
            .unwrap();
        mgr.remove_forward(&settings, "SERIAL123", 38271)
            .await
            .unwrap();

        let calls = runner.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(
            calls[0].1,
            vec!["-s", "SERIAL123", "forward", "tcp:38271", "tcp:38271"]
        );
        assert_eq!(
            calls[1].1,
            vec!["-s", "SERIAL123", "forward", "--remove", "tcp:38271"]
        );

        let _ = std::fs::remove_file(&dummy_adb);
    }
}
