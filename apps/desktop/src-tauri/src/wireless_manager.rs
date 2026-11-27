use crate::adb::{detect_adb_executable, is_wireless_serial, AdbManager, CommandRunner};
use crate::input::config_store::InputConfigStore;
use crate::models::{
    AdbDevice, AdbDeviceState, DesktopSettings, KnownDevicePreference, TransportKind,
    WirelessMdnsService, WirelessPhase, WirelessStateInfo,
};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn validate_host_and_port(host: &str, port: u16) -> Result<(String, u16), String> {
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return Err("Target IP address or host must not be empty.".to_string());
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c == ';' || c == '&' || c == '|') {
        return Err("Target IP address contains invalid characters.".to_string());
    }
    if port == 0 {
        return Err("Port must be between 1 and 65535.".to_string());
    }
    Ok((trimmed.to_string(), port))
}

pub fn validate_wireless_pairing_code(code: &str) -> Result<String, String> {
    let trimmed = code.trim();
    if trimmed.len() != 6 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err("Android Wireless Debugging pairing code must be 6 digits.".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn parse_mdns_services_output(stdout: &str) -> Vec<WirelessMdnsService> {
    let mut services = Vec::new();
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("List of discovered") || line.starts_with('*') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let instance_name = parts[0].to_string();
        let service_type = parts[1].to_string();
        let address = parts[2].to_string();

        if let Some((host, port_str)) = address.rsplit_once(':') {
            if let Ok(port) = port_str.parse::<u16>() {
                let is_pairing_service = service_type.contains("_adb-tls-pairing._tcp");
                services.push(WirelessMdnsService {
                    instance_name,
                    service_type,
                    host: host.trim_matches(['[', ']']).to_string(),
                    port,
                    address,
                    is_pairing_service,
                });
            }
        }
    }
    services
}

pub fn parse_wlan_ipv4_output(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("inet ") {
            if let Some(ip_cidr) = rest.split_whitespace().next() {
                let ip = ip_cidr.split('/').next().unwrap_or(ip_cidr).trim();
                if !ip.is_empty() && ip != "127.0.0.1" {
                    return Some(ip.to_string());
                }
            }
        }
    }
    None
}

pub struct WirelessManager<R: CommandRunner> {
    runner: R,
    store: Arc<InputConfigStore>,
    state: Mutex<WirelessStateInfo>,
    legacy_usb_serial: Mutex<Option<String>>,
}

impl<R: CommandRunner> WirelessManager<R> {
    pub fn new(runner: R, store: Arc<InputConfigStore>) -> Self {
        Self {
            runner,
            store,
            state: Mutex::new(WirelessStateInfo::default()),
            legacy_usb_serial: Mutex::new(None),
        }
    }

    pub async fn get_state(&self) -> WirelessStateInfo {
        self.state.lock().await.clone()
    }

    pub async fn set_selected_transport(&self, transport: String) -> Result<WirelessStateInfo, String> {
        let normalized = match transport.trim().to_lowercase().as_str() {
            "usb" => "usb",
            "wifi" => "wifi",
            other => {
                return Err(format!(
                    "Invalid transport `{other}`: expected `usb` or `wifi`."
                ))
            }
        };
        let mut st = self.state.lock().await;
        st.selected_transport = normalized.to_string();
        Ok(st.clone())
    }

    pub async fn list_known_devices(&self) -> Result<Vec<KnownDevicePreference>, String> {
        self.store.list_device_preferences()
    }

    pub async fn forget_known_device(&self, serial: &str) -> Result<Vec<KnownDevicePreference>, String> {
        self.store.delete_device_preference(serial)?;
        self.store.list_device_preferences()
    }

    pub async fn discover_mdns(&self, settings: &DesktopSettings) -> Result<WirelessStateInfo, String> {
        {
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::Discovering;
            st.last_error = None;
        }

        let adb = detect_adb_executable(settings.adb_path_override.as_deref())
            .ok_or_else(|| "Authoritative ADB executable was not found.".to_string())?;
        let adb_str = adb.to_string_lossy().to_string();

        let check_out = self
            .runner
            .run(&adb_str, &["mdns".to_string(), "check".to_string()])
            .await?;
        let mdns_supported = check_out.success
            && !check_out.stdout.to_lowercase().contains("mdns daemon unavailable");
        let mdns_msg = if check_out.stdout.trim().is_empty() {
            check_out.stderr.trim().to_string()
        } else {
            check_out.stdout.trim().to_string()
        };

        let services = if mdns_supported {
            let svc_out = self
                .runner
                .run(&adb_str, &["mdns".to_string(), "services".to_string()])
                .await?;
            if svc_out.success {
                parse_mdns_services_output(&svc_out.stdout)
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let mut st = self.state.lock().await;
        st.mdns_supported = mdns_supported;
        st.mdns_message = Some(mdns_msg);
        st.discovered_services = services.clone();
        if st.active_serial.is_some() {
            st.phase = WirelessPhase::Connected;
        } else if services.iter().any(|s| s.is_pairing_service) {
            st.phase = WirelessPhase::PairingRequired;
        } else {
            st.phase = WirelessPhase::Disconnected;
        }
        st.troubleshooting_hint = if !mdns_supported {
            Some("mDNS discovery unavailable; use Manual IP and Port fallback from Android Developer Options -> Wireless Debugging.".to_string())
        } else if services.is_empty() {
            Some("No wireless ADB services advertised yet. Ensure Phone and Windows PC are on the same Wi-Fi network and Wireless Debugging is enabled on Android 11+.".to_string())
        } else {
            None
        };
        Ok(st.clone())
    }

    /// Android 11+ native Wireless Debugging pairing (`adb pair <host>:<port> <code>`).
    /// Never logs or persists the pairing code.
    pub async fn pair_device(
        &self,
        settings: &DesktopSettings,
        host: String,
        port: u16,
        pairing_code: String,
    ) -> Result<WirelessStateInfo, String> {
        let (clean_host, clean_port) = validate_host_and_port(&host, port)?;
        let clean_code = validate_wireless_pairing_code(&pairing_code)?;

        {
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::Pairing;
            st.last_error = None;
        }

        let adb = detect_adb_executable(settings.adb_path_override.as_deref())
            .ok_or_else(|| "Authoritative ADB executable was not found.".to_string())?;
        let adb_str = adb.to_string_lossy().to_string();
        let endpoint = format!("{clean_host}:{clean_port}");

        let args = vec!["pair".to_string(), endpoint.clone(), clean_code];
        let out = self.runner.run(&adb_str, &args).await?;
        let combined = format!("{}\n{}", out.stdout, out.stderr);
        let lower = combined.to_lowercase();

        if out.success && lower.contains("successfully paired") {
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::Disconnected;
            st.selected_transport = "wifi".to_string();
            st.last_error = None;
            st.troubleshooting_hint = Some(
                "Pairing succeeded. Now connect using the main IP address and Connection Port shown on the Wireless Debugging screen (not the pairing port)."
                    .to_string(),
            );
            return Ok(st.clone());
        }

        let err_msg = if lower.contains("wrong") || lower.contains("failed: ") {
            "Wireless pairing rejected or expired. Generate a fresh 6-digit pairing code on your Android 11+ device and retry."
                .to_string()
        } else {
            format!(
                "Wireless pairing failed for {endpoint}: {}",
                combined.trim()
            )
        };

        let mut st = self.state.lock().await;
        st.phase = WirelessPhase::ConnectionFailed;
        st.last_error = Some(err_msg.clone());
        st.troubleshooting_hint = Some(
            "Verify the pairing IP/port (different from the connection port) and ensure both devices are on the same local Wi-Fi subnet."
                .to_string(),
        );
        Err(err_msg)
    }

    pub async fn connect_device(
        &self,
        adb_mgr: &AdbManager<R>,
        settings: &DesktopSettings,
        host: String,
        port: u16,
    ) -> Result<WirelessStateInfo, String> {
        let (clean_host, clean_port) = validate_host_and_port(&host, port)?;
        let endpoint = format!("{clean_host}:{clean_port}");

        {
            let mut st = self.state.lock().await;
            if st.phase != WirelessPhase::Reconnecting {
                st.phase = WirelessPhase::Connecting;
            }
            st.last_error = None;
        }

        let adb = detect_adb_executable(settings.adb_path_override.as_deref())
            .ok_or_else(|| "Authoritative ADB executable was not found.".to_string())?;
        let adb_str = adb.to_string_lossy().to_string();

        let out = self
            .runner
            .run(&adb_str, &["connect".to_string(), endpoint.clone()])
            .await?;
        let combined = format!("{}\n{}", out.stdout, out.stderr);
        let lower = combined.to_lowercase();

        if !out.success
            || lower.contains("failed to connect")
            || lower.contains("cannot connect")
            || lower.contains("unable to connect")
        {
            let msg = format!(
                "Could not connect to {endpoint}: {}. Check that Wireless Debugging is enabled and the phone is on the same Wi-Fi network.",
                combined.trim()
            );
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::ConnectionFailed;
            st.last_error = Some(msg.clone());
            st.troubleshooting_hint = Some(
                "If your phone switched Wi-Fi networks or restarted Wireless Debugging, the port or IP may have changed."
                    .to_string(),
            );
            return Err(msg);
        }

        // Verify device authorization state in `adb devices -l`
        let devices = adb_mgr.list_devices(settings).await?;
        let matched = devices
            .iter()
            .find(|d| d.serial == endpoint || d.serial.starts_with(&format!("{clean_host}:")));

        let Some(dev) = matched else {
            let msg = format!(
                "ADB connected to {endpoint} but the device did not appear in `adb devices`."
            );
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::ConnectionFailed;
            st.last_error = Some(msg.clone());
            return Err(msg);
        };

        if dev.state == AdbDeviceState::Unauthorized {
            let msg = format!(
                "Wireless device `{}` requires authorization. Accept the debugging prompt on your phone or re-pair.",
                dev.serial
            );
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::AuthorizationRequired;
            st.active_serial = Some(dev.serial.clone());
            st.active_host = Some(clean_host);
            st.active_port = Some(clean_port);
            st.last_error = Some(msg.clone());
            return Err(msg);
        }

        if dev.state != AdbDeviceState::Device {
            let msg = format!(
                "Wireless device `{}` is in state `{:?}`.",
                dev.serial, dev.state
            );
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::ConnectionFailed;
            st.last_error = Some(msg.clone());
            return Err(msg);
        }

        // Persist strictly non-sensitive device preference in SQLite
        let _ = self.store.save_device_preference(&KnownDevicePreference {
            serial: dev.serial.clone(),
            label: dev.model.clone().unwrap_or_else(|| dev.serial.clone()),
            preferred_transport: TransportKind::WifiAdb,
            last_host: Some(clean_host.clone()),
            last_port: Some(clean_port),
            last_connected_at_ms: now_ms(),
        });

        let mut st = self.state.lock().await;
        st.phase = WirelessPhase::Connected;
        st.selected_transport = "wifi".to_string();
        st.active_serial = Some(dev.serial.clone());
        st.active_host = Some(clean_host);
        st.active_port = Some(clean_port);
        st.last_error = None;
        st.troubleshooting_hint = None;
        Ok(st.clone())
    }

    /// Optional Android 10 & older USB-bootstrap workflow (`adb tcpip <port>` -> `adb connect`).
    pub async fn bootstrap_legacy_tcpip(
        &self,
        adb_mgr: &AdbManager<R>,
        settings: &DesktopSettings,
        usb_serial: String,
        port: u16,
    ) -> Result<WirelessStateInfo, String> {
        if usb_serial.trim().is_empty() || is_wireless_serial(&usb_serial) {
            return Err("Select an authorized USB-connected Android device first.".to_string());
        }
        if port < 1024 {
            return Err("Legacy ADB TCP/IP port must be >= 1024 (default 5555).".to_string());
        }

        let devices = adb_mgr.list_devices(settings).await?;
        let usb_dev = devices
            .iter()
            .find(|d| d.serial == usb_serial)
            .ok_or_else(|| format!("USB device `{usb_serial}` is not connected."))?;
        if usb_dev.state != AdbDeviceState::Device {
            return Err(format!(
                "USB device `{usb_serial}` is not authorized (state: {:?}).",
                usb_dev.state
            ));
        }

        let adb = detect_adb_executable(settings.adb_path_override.as_deref())
            .ok_or_else(|| "Authoritative ADB executable was not found.".to_string())?;
        let adb_str = adb.to_string_lossy().to_string();

        // Query device wlan0 IPv4 before switching adbd to tcpip
        let ip_out = self
            .runner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    usb_serial.clone(),
                    "shell".to_string(),
                    "ip".to_string(),
                    "-f".to_string(),
                    "inet".to_string(),
                    "addr".to_string(),
                    "show".to_string(),
                    "wlan0".to_string(),
                ],
            )
            .await?;
        let wlan_ip = parse_wlan_ipv4_output(&ip_out.stdout).ok_or_else(|| {
            "Could not detect an active Wi-Fi (wlan0) IPv4 address on the Android device. Connect the phone to Wi-Fi first."
                .to_string()
        })?;

        let tcpip_out = self
            .runner
            .run(
                &adb_str,
                &[
                    "-s".to_string(),
                    usb_serial.clone(),
                    "tcpip".to_string(),
                    port.to_string(),
                ],
            )
            .await?;
        if !tcpip_out.success {
            return Err(format!(
                "Failed enabling legacy ADB TCP/IP mode: {}",
                tcpip_out.stderr.trim()
            ));
        }

        *self.legacy_usb_serial.lock().await = Some(usb_serial);
        {
            let mut st = self.state.lock().await;
            st.legacy_tcpip_active = true;
        }

        self.connect_device(adb_mgr, settings, wlan_ip, port).await
    }

    /// Gently discovers authorized wireless phones via mDNS or saved endpoints and connects if available.
    /// Does not run endless retries or expose raw endpoints on failure.
    pub async fn auto_connect_known_wireless(
        &self,
        adb_mgr: &AdbManager<R>,
        settings: &DesktopSettings,
    ) -> Result<WirelessStateInfo, String> {
        {
            let st = self.state.lock().await;
            if st.phase == WirelessPhase::Connected && st.active_serial.is_some() {
                return Ok(st.clone());
            }
        }

        let devices = adb_mgr.list_devices(settings).await.unwrap_or_default();
        if let Some(existing_wifi) = devices
            .iter()
            .find(|d| is_wireless_serial(&d.serial) && d.state == AdbDeviceState::Device)
        {
            let (host, port) = existing_wifi
                .serial
                .rsplit_once(':')
                .and_then(|(h, p)| p.parse::<u16>().ok().map(|pn| (h.to_string(), pn)))
                .unwrap_or_else(|| (existing_wifi.serial.clone(), 5555));
            let mut st = self.state.lock().await;
            st.phase = WirelessPhase::Connected;
            st.active_serial = Some(existing_wifi.serial.clone());
            st.active_host = Some(host);
            st.active_port = Some(port);
            st.last_error = None;
            return Ok(st.clone());
        }

        if let Ok(mdns) = self.discover_mdns(settings).await {
            if let Some(connect_svc) = mdns
                .discovered_services
                .into_iter()
                .find(|s| !s.is_pairing_service)
            {
                if let Ok(connected) = self
                    .connect_device(adb_mgr, settings, connect_svc.host, connect_svc.port)
                    .await
                {
                    return Ok(connected);
                }
            }
        }

        if let Ok(known) = self.store.list_device_preferences() {
            for kd in known {
                if kd.preferred_transport == TransportKind::WifiAdb {
                    if let (Some(h), Some(p)) = (kd.last_host, kd.last_port) {
                        if let Ok(connected) = self.connect_device(adb_mgr, settings, h, p).await {
                            return Ok(connected);
                        }
                    }
                }
            }
        }

        Ok(self.get_state().await)
    }

    pub async fn disconnect_wireless(&self, settings: &DesktopSettings) -> Result<WirelessStateInfo, String> {
        let (endpoint, legacy_active) = {
            let st = self.state.lock().await;
            (st.active_serial.clone(), st.legacy_tcpip_active)
        };

        if let Some(adb) = detect_adb_executable(settings.adb_path_override.as_deref()) {
            let adb_str = adb.to_string_lossy().to_string();
            if let Some(ep) = endpoint {
                let _ = self
                    .runner
                    .run(&adb_str, &["disconnect".to_string(), ep])
                    .await;
            }
            if legacy_active {
                if let Some(usb_serial) = self.legacy_usb_serial.lock().await.take() {
                    // Restore USB-only adbd mode if the USB cable is still attached
                    let _ = self
                        .runner
                        .run(&adb_str, &["-s".to_string(), usb_serial, "usb".to_string()])
                        .await;
                }
            }
        }

        let mut st = self.state.lock().await;
        st.phase = WirelessPhase::Disconnected;
        st.active_serial = None;
        st.active_host = None;
        st.active_port = None;
        st.legacy_tcpip_active = false;
        st.last_error = None;
        st.troubleshooting_hint = None;
        Ok(st.clone())
    }

    /// Bounded single-attempt reconnect (no endless automatic retry loop).
    pub async fn reconnect_wireless(
        &self,
        adb_mgr: &AdbManager<R>,
        settings: &DesktopSettings,
        host: Option<String>,
        port: Option<u16>,
    ) -> Result<WirelessStateInfo, String> {
        let (target_host, target_port) = {
            let mut st = self.state.lock().await;
            let h = host.or_else(|| st.active_host.clone());
            let p = port.or(st.active_port);
            let Some(host_val) = h else {
                return Err("No previous wireless host to reconnect to.".to_string());
            };
            let Some(port_val) = p else {
                return Err("No previous wireless port to reconnect to.".to_string());
            };
            st.phase = WirelessPhase::Reconnecting;
            st.last_error = None;
            (host_val, port_val)
        };

        self.connect_device(adb_mgr, settings, target_host, target_port)
            .await
    }

    /// Checks live ADB device list against active wireless session to detect Wi-Fi drops,
    /// IP changes, disabled Wireless Debugging, or revoked ADB authorization.
    /// Returns `Some(lost_serial)` when active wireless resources must be cleaned up.
    pub async fn sync_health_with_devices(&self, devices: &[AdbDevice]) -> Option<String> {
        let mut st = self.state.lock().await;
        if st.phase != WirelessPhase::Connected {
            return None;
        }
        let active = st.active_serial.clone()?;
        match devices.iter().find(|d| d.serial == active) {
            Some(dev) if dev.state == AdbDeviceState::Device => None,
            Some(dev) if dev.state == AdbDeviceState::Unauthorized => {
                st.phase = WirelessPhase::AuthorizationRequired;
                st.last_error = Some(
                    "Wireless ADB authorization was revoked on Android. Re-authorize or re-pair your device."
                        .to_string(),
                );
                st.troubleshooting_hint = Some(
                    "Open Android Developer Options -> Wireless Debugging and pair again if needed."
                        .to_string(),
                );
                Some(active)
            }
            Some(dev) => {
                st.phase = WirelessPhase::ConnectionFailed;
                st.last_error = Some(format!(
                    "Wireless connection lost (device state: {:?}). Phone may have changed Wi-Fi network or IP address.",
                    dev.state
                ));
                st.troubleshooting_hint = Some(
                    "Verify Wi-Fi is connected on the same network and click Reconnect or scan mDNS."
                        .to_string(),
                );
                Some(active)
            }
            None => {
                st.phase = WirelessPhase::ConnectionFailed;
                st.last_error = Some(
                    "Wireless ADB device disappeared. Wi-Fi signal dropped, Wireless Debugging was turned off, or device IP changed."
                        .to_string(),
                );
                st.troubleshooting_hint = Some(
                    "Check Wireless Debugging on Android and click Reconnect or pair again."
                        .to_string(),
                );
                Some(active)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::CommandOutput;
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::Mutex as StdMutex;

    #[derive(Clone, Default)]
    struct MockWirelessRunner {
        calls: Arc<StdMutex<Vec<Vec<String>>>>,
        queue: Arc<StdMutex<Vec<CommandOutput>>>,
    }

    impl MockWirelessRunner {
        fn with_outputs(outputs: Vec<CommandOutput>) -> Self {
            Self {
                calls: Arc::new(StdMutex::new(Vec::new())),
                queue: Arc::new(StdMutex::new(outputs)),
            }
        }
    }

    impl CommandRunner for MockWirelessRunner {
        fn run<'a>(
            &'a self,
            _program: &'a str,
            args: &'a [String],
        ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
            let args = args.to_vec();
            Box::pin(async move {
                self.calls.lock().unwrap().push(args);
                let mut q = self.queue.lock().unwrap();
                if q.is_empty() {
                    Ok(CommandOutput {
                        success: true,
                        stdout: String::new(),
                        stderr: String::new(),
                    })
                } else {
                    Ok(q.remove(0))
                }
            })
        }
    }

    #[test]
    fn parses_mdns_pairing_and_connect_services_and_wlan_ip() {
        let mdns = "\
adb-RF8M90ABCDE-xyz   _adb-tls-pairing._tcp.   192.168.1.42:37123
adb-RF8M90ABCDE-abc   _adb-tls-connect._tcp.   192.168.1.42:41891
";
        let services = parse_mdns_services_output(mdns);
        assert_eq!(services.len(), 2);
        assert!(services[0].is_pairing_service);
        assert_eq!(services[0].host, "192.168.1.42");
        assert_eq!(services[0].port, 37123);
        assert!(!services[1].is_pairing_service);
        assert_eq!(services[1].port, 41891);

        let ip_out = "3: wlan0: <BROADCAST,MULTICAST,UP>\n    inet 192.168.1.42/24 brd 192.168.1.255 scope global wlan0\n";
        assert_eq!(parse_wlan_ipv4_output(ip_out).as_deref(), Some("192.168.1.42"));
    }

    #[tokio::test]
    async fn android_11_pairing_never_leaks_code_and_handles_wrong_code() {
        let runner = MockWirelessRunner::with_outputs(vec![
            CommandOutput {
                success: true,
                stdout: "Successfully paired to 192.168.1.42:37123 [guid=adb-123]\n".to_string(),
                stderr: String::new(),
            },
            CommandOutput {
                success: false,
                stdout: String::new(),
                stderr: "Failed: Wrong password/pairing code\n".to_string(),
            },
        ]);
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let wm = WirelessManager::new(runner.clone(), store);

        let ok = wm
            .pair_device(
                &DesktopSettings::default(),
                "192.168.1.42".to_string(),
                37123,
                "482913".to_string(),
            )
            .await
            .unwrap();
        assert_eq!(ok.phase, WirelessPhase::Disconnected);

        let err = wm
            .pair_device(
                &DesktopSettings::default(),
                "192.168.1.42".to_string(),
                37123,
                "999999".to_string(),
            )
            .await
            .unwrap_err();
        assert!(err.contains("rejected or expired"));
        assert!(!err.contains("999999"));
        assert!(!wm.get_state().await.last_error.unwrap().contains("999999"));

        let calls = runner.calls.lock().unwrap();
        assert_eq!(calls[0], vec!["pair", "192.168.1.42:37123", "482913"]);
    }

    #[tokio::test]
    async fn connects_persists_non_sensitive_pref_detects_drop_and_reconnects() {
        let runner = MockWirelessRunner::with_outputs(vec![
            // 1. adb connect
            CommandOutput {
                success: true,
                stdout: "connected to 192.168.1.42:41891\n".to_string(),
                stderr: String::new(),
            },
            // 2. adb devices -l
            CommandOutput {
                success: true,
                stdout: "List of devices attached\n192.168.1.42:41891     device product:oriole model:Pixel_6 transport_id:9\n".to_string(),
                stderr: String::new(),
            },
            // 3. pm path companion check
            CommandOutput {
                success: false,
                stdout: String::new(),
                stderr: String::new(),
            },
            // 4. reconnect adb connect
            CommandOutput {
                success: true,
                stdout: "connected to 192.168.1.42:41891\n".to_string(),
                stderr: String::new(),
            },
            // 5. reconnect adb devices -l (unauthorized!)
            CommandOutput {
                success: true,
                stdout: "List of devices attached\n192.168.1.42:41891     unauthorized transport_id:10\n".to_string(),
                stderr: String::new(),
            },
        ]);
        let adb_mgr = AdbManager::new(runner.clone());
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let wm = WirelessManager::new(runner, store.clone());
        let settings = DesktopSettings::default();

        let connected = wm
            .connect_device(&adb_mgr, &settings, "192.168.1.42".to_string(), 41891)
            .await
            .unwrap();
        assert_eq!(connected.phase, WirelessPhase::Connected);
        assert_eq!(connected.active_serial.as_deref(), Some("192.168.1.42:41891"));

        let saved = store.list_device_preferences().unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].preferred_transport, TransportKind::WifiAdb);
        assert_eq!(saved[0].last_port, Some(41891));

        // Simulate device dropping off Wi-Fi
        let lost = wm.sync_health_with_devices(&[]).await;
        assert_eq!(lost.as_deref(), Some("192.168.1.42:41891"));
        assert_eq!(wm.get_state().await.phase, WirelessPhase::ConnectionFailed);

        // Reconnect detects revoked authorization and requires user action
        let err = wm
            .reconnect_wireless(&adb_mgr, &settings, None, None)
            .await
            .unwrap_err();
        assert!(err.contains("requires authorization"));
        assert_eq!(wm.get_state().await.phase, WirelessPhase::AuthorizationRequired);

        // Disconnect clears wireless state
        let disc = wm.disconnect_wireless(&settings).await.unwrap();
        assert_eq!(disc.phase, WirelessPhase::Disconnected);
        assert!(disc.active_serial.is_none());
    }

    #[tokio::test]
    async fn legacy_android_10_usb_bootstrap_switches_tcpip_and_restores_usb_on_disconnect() {
        let runner = MockWirelessRunner::with_outputs(vec![
            // 1. list_devices (USB check)
            CommandOutput {
                success: true,
                stdout: "List of devices attached\nUSB_OLD_DEV            device model:Moto_G8 transport_id:1\n".to_string(),
                stderr: String::new(),
            },
            // 2. pm path
            CommandOutput {
                success: false,
                stdout: String::new(),
                stderr: String::new(),
            },
            // 3. ip addr show wlan0
            CommandOutput {
                success: true,
                stdout: "    inet 192.168.1.77/24 brd 192.168.1.255 scope global wlan0\n".to_string(),
                stderr: String::new(),
            },
            // 4. adb tcpip 5555
            CommandOutput {
                success: true,
                stdout: "restarting in TCP mode port: 5555\n".to_string(),
                stderr: String::new(),
            },
            // 5. adb connect 192.168.1.77:5555
            CommandOutput {
                success: true,
                stdout: "connected to 192.168.1.77:5555\n".to_string(),
                stderr: String::new(),
            },
            // 6. list_devices verify wireless
            CommandOutput {
                success: true,
                stdout: "List of devices attached\n192.168.1.77:5555      device model:Moto_G8 transport_id:2\n".to_string(),
                stderr: String::new(),
            },
            // 7. pm path
            CommandOutput {
                success: false,
                stdout: String::new(),
                stderr: String::new(),
            },
        ]);
        let adb_mgr = AdbManager::new(runner.clone());
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let wm = WirelessManager::new(runner.clone(), store);
        let settings = DesktopSettings::default();

        let st = wm
            .bootstrap_legacy_tcpip(&adb_mgr, &settings, "USB_OLD_DEV".to_string(), 5555)
            .await
            .unwrap();
        assert_eq!(st.phase, WirelessPhase::Connected);
        assert!(st.legacy_tcpip_active);
        assert_eq!(st.active_serial.as_deref(), Some("192.168.1.77:5555"));

        wm.disconnect_wireless(&settings).await.unwrap();
        let calls = runner.calls.lock().unwrap();
        assert!(calls.iter().any(|c| c == &vec!["-s", "USB_OLD_DEV", "tcpip", "5555"]));
        assert!(calls.iter().any(|c| c == &vec!["disconnect", "192.168.1.77:5555"]));
        assert!(calls.iter().any(|c| c == &vec!["-s", "USB_OLD_DEV", "usb"]));
    }
}
