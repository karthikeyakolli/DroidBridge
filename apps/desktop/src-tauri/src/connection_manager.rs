use crate::adb::{is_wireless_serial, AdbManager, CommandRunner, SystemCommandRunner};
use crate::bridge_client::BridgeClient;
use crate::input::config_store::InputConfigStore;
use crate::models::{ConnectionSessionInfo, DesktopSettings, SessionPhase, TransportKind};
use droidbridge_protocol::DeviceStatusPayload;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn sanitize_settings(mut settings: DesktopSettings) -> DesktopSettings {
    if settings.preferred_local_port < 1024 {
        settings.preferred_local_port = 38271;
    }
    if settings.remote_companion_port < 1024 {
        settings.remote_companion_port = 38271;
    }
    settings.refresh_interval_seconds = settings.refresh_interval_seconds.clamp(2, 60);
    settings.adb_path_override = settings
        .adb_path_override
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    settings.companion_apk_path_override = settings
        .companion_apk_path_override
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    settings.scrcpy_path_override = settings
        .scrcpy_path_override
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    settings
}

pub struct ConnectionState<R: CommandRunner = SystemCommandRunner> {
    pub adb: AdbManager<R>,
    store: Option<Arc<InputConfigStore>>,
    inner: Mutex<ManagerInner>,
}

struct ManagerInner {
    pub settings: DesktopSettings,
    pub session: ConnectionSessionInfo,
    pub client: Option<BridgeClient>,
}

impl Default for ConnectionState<SystemCommandRunner> {
    fn default() -> Self {
        Self::new(SystemCommandRunner)
    }
}

impl<R: CommandRunner> ConnectionState<R> {
    pub fn new(runner: R) -> Self {
        Self::with_optional_store(runner, None)
    }

    pub fn with_store(runner: R, store: Arc<InputConfigStore>) -> Self {
        Self::with_optional_store(runner, Some(store))
    }

    fn with_optional_store(runner: R, store: Option<Arc<InputConfigStore>>) -> Self {
        let settings = store
            .as_ref()
            .and_then(|s| s.load_settings().ok().flatten())
            .map(sanitize_settings)
            .unwrap_or_default();
        let session = ConnectionSessionInfo {
            remote_port: settings.remote_companion_port,
            ..Default::default()
        };
        Self {
            adb: AdbManager::new(runner),
            store,
            inner: Mutex::new(ManagerInner {
                settings,
                session,
                client: None,
            }),
        }
    }

    pub async fn get_settings(&self) -> DesktopSettings {
        self.inner.lock().await.settings.clone()
    }

    pub async fn update_settings(&self, next: DesktopSettings) -> DesktopSettings {
        let sanitized = sanitize_settings(next);
        if let Some(ref store) = self.store {
            let _ = store.save_settings(&sanitized);
        }
        let mut guard = self.inner.lock().await;
        guard.settings = sanitized.clone();
        if guard.session.phase == SessionPhase::Idle {
            guard.session.remote_port = sanitized.remote_companion_port;
        }
        sanitized
    }

    pub async fn get_session_state(&self) -> ConnectionSessionInfo {
        self.inner.lock().await.session.clone()
    }

    pub async fn begin_usb_connection(&self, serial: String) -> Result<ConnectionSessionInfo, String> {
        let _ = self.disconnect_session().await;

        let settings = self.get_settings().await;
        let local_port = settings.preferred_local_port;
        let remote_port = settings.remote_companion_port;
        let transport = if is_wireless_serial(&serial) {
            TransportKind::WifiAdb
        } else {
            TransportKind::UsbAdb
        };

        {
            let mut guard = self.inner.lock().await;
            guard.session = ConnectionSessionInfo {
                phase: SessionPhase::Forwarding,
                transport: transport.clone(),
                device_serial: Some(serial.clone()),
                local_port: Some(local_port),
                remote_port,
                ..Default::default()
            };
        }

        if let Err(err) = self
            .adb
            .forward_port(&settings, &serial, local_port, remote_port)
            .await
        {
            self.set_error_state(err.clone()).await;
            return Err(err);
        }

        match self
            .establish_hello(
                "127.0.0.1",
                local_port,
                transport,
                Some(serial.clone()),
                remote_port,
            )
            .await
        {
            Ok(session) => Ok(session),
            Err(err) => {
                // Clean up temporary ADB port forward when handshake fails
                let _ = self.adb.remove_forward(&settings, &serial, local_port).await;
                Err(err)
            }
        }
    }

    /// User-friendly one-click connect: checks authorization, auto-installs bundled companion if missing,
    /// forwards loopback port, auto-launches DroidBridge Mobile (`auto_start=true`) if not yet listening,
    /// and completes the HELLO handshake ready for 6-digit PIN entry.
    pub async fn smart_connect_device(
        &self,
        serial: String,
    ) -> Result<ConnectionSessionInfo, String> {
        let settings = self.get_settings().await;
        let devices = self.adb.list_devices(&settings).await?;
        let target = devices
            .iter()
            .find(|d| d.serial == serial)
            .ok_or_else(|| {
                if devices.is_empty() {
                    "No Android phone found. Plug in your phone with a USB cable or connect over Wi-Fi first."
                        .to_string()
                } else {
                    "The selected phone is no longer available. Refresh devices and try again."
                        .to_string()
                }
            })?;

        match target.state {
            crate::models::AdbDeviceState::Device => {}
            crate::models::AdbDeviceState::Unauthorized => {
                return Err(
                    "Unlock your phone screen and tap \"Allow\" on the USB debugging popup."
                        .to_string(),
                );
            }
            crate::models::AdbDeviceState::Offline => {
                return Err(
                    "Phone connection looks offline. Unplug and reconnect the cable or Wi-Fi connection."
                        .to_string(),
                );
            }
            _ => {
                return Err(format!(
                    "Phone is currently in `{:?}` mode and cannot connect yet.",
                    target.state
                ));
            }
        }

        if !target.companion_installed {
            let apk = crate::adb::detect_bundled_apk(settings.companion_apk_path_override.as_deref())
                .ok_or_else(|| {
                    "DroidBridge Mobile app installer is missing. Check Companion APK path in Settings."
                        .to_string()
                })?;
            self.adb.install_companion(&settings, &serial, &apk).await?;
        }

        match self.begin_usb_connection(serial.clone()).await {
            Ok(session) => return Ok(session),
            Err(_) => {
                // Auto-launch companion with auto_start=true and wait briefly for listener startup
                self.adb
                    .launch_companion_with_options(&settings, &serial, true)
                    .await?;
            }
        }

        for attempt in 0..10 {
            tokio::time::sleep(std::time::Duration::from_millis(450)).await;
            match self.begin_usb_connection(serial.clone()).await {
                Ok(session) => return Ok(session),
                Err(err) if attempt == 9 => {
                    return Err(format!(
                        "Opened DroidBridge Mobile on your phone, but the link did not respond yet ({err})."
                    ));
                }
                Err(_) => continue,
            }
        }

        unreachable!()
    }

    pub async fn begin_direct_connection(
        &self,
        host: String,
        port: u16,
    ) -> Result<ConnectionSessionInfo, String> {
        let _ = self.disconnect_session().await;
        self.establish_hello(
            &host,
            port,
            TransportKind::UsbAdb,
            Some(format!("loopback:{port}")),
            port,
        )
        .await
    }

    async fn establish_hello(
        &self,
        host: &str,
        local_port: u16,
        transport: TransportKind,
        device_serial: Option<String>,
        remote_port: u16,
    ) -> Result<ConnectionSessionInfo, String> {
        {
            let mut guard = self.inner.lock().await;
            guard.session.phase = SessionPhase::Connecting;
        }

        let mut client = match BridgeClient::connect(host, local_port).await {
            Ok(c) => c,
            Err(err) => {
                let guidance = format!(
                    "{err}. Ensure DroidBridge Mobile is open on your phone and a companion session has been started."
                );
                self.set_error_state(guidance.clone()).await;
                return Err(guidance);
            }
        };

        let hello = match client.hello().await {
            Ok(h) => h,
            Err(err) => {
                let guidance = format!(
                    "{err} Ensure DroidBridge Mobile is open on your phone and a companion session has been started."
                );
                self.set_error_state(guidance.clone()).await;
                return Err(guidance);
            }
        };

        let next_session = ConnectionSessionInfo {
            phase: SessionPhase::AwaitingPairing,
            transport,
            device_serial,
            local_port: Some(local_port),
            remote_port,
            session_id: Some(hello.session_id),
            connected_at_ms: None,
            last_ping_rtt_ms: None,
            remaining_auth_attempts: Some(hello.max_auth_attempts),
            device_status: None,
            last_error: None,
        };

        let mut guard = self.inner.lock().await;
        guard.client = Some(client);
        guard.session = next_session.clone();
        Ok(next_session)
    }

    pub async fn submit_pairing_code(
        &self,
        pairing_code: String,
    ) -> Result<ConnectionSessionInfo, String> {
        let (mut client, transport_str) = {
            let mut guard = self.inner.lock().await;
            guard.session.phase = SessionPhase::Authenticating;
            let t_str = match guard.session.transport {
                TransportKind::WifiAdb => "wifi-adb",
                TransportKind::WifiTcp => "wifi-tcp",
                TransportKind::UsbAdb => "usb-adb",
            };
            let c = guard
                .client
                .take()
                .ok_or_else(|| "No pending companion connection. Connect to a device first.".to_string())?;
            (c, t_str)
        };

        let auth_res = client.authenticate(&pairing_code, Some(transport_str)).await;
        match auth_res {
            Ok(auth) => {
                let status = match client.get_device_status().await {
                    Ok(status) => status,
                    Err(err) => {
                        let guidance = format!(
                            "Authenticated session `{}` but failed reading device status: {err}",
                            auth.session_id
                        );
                        self.set_error_state(guidance.clone()).await;
                        return Err(guidance);
                    }
                };
                let rtt = client.ping().await.ok();

                let mut guard = self.inner.lock().await;
                guard.client = Some(client);
                guard.session.phase = SessionPhase::Connected;
                guard.session.session_id = Some(auth.session_id);
                guard.session.connected_at_ms = Some(now_ms());
                guard.session.last_ping_rtt_ms = rtt;
                guard.session.remaining_auth_attempts = None;
                guard.session.device_status = Some(status);
                guard.session.last_error = None;
                Ok(guard.session.clone())
            }
            Err(err) => {
                let locked = err.contains("AuthLocked") || err.contains("AuthExpired");
                let cleanup_target = {
                    let mut guard = self.inner.lock().await;
                    if locked {
                        guard.session.phase = SessionPhase::Error;
                        guard.session.last_error = Some(err.clone());
                        let serial = guard.session.device_serial.take();
                        let port = guard.session.local_port.take();
                        let transport = guard.session.transport.clone();
                        let settings = guard.settings.clone();
                        Some((serial, port, transport, settings))
                    } else {
                        guard.session.phase = SessionPhase::AwaitingPairing;
                        if let Some(rem) = guard.session.remaining_auth_attempts {
                            guard.session.remaining_auth_attempts = Some(rem.saturating_sub(1));
                        }
                        guard.session.last_error = Some(err.clone());
                        guard.client = Some(client);
                        None
                    }
                };
                if let Some((Some(serial), Some(port), transport, settings)) = cleanup_target {
                    if matches!(transport, TransportKind::UsbAdb | TransportKind::WifiAdb)
                        && !serial.starts_with("loopback:")
                    {
                        let _ = self.adb.remove_forward(&settings, &serial, port).await;
                    }
                }
                Err(err)
            }
        }
    }

    pub async fn refresh_device_status(&self) -> Result<DeviceStatusPayload, String> {
        let mut client = {
            let mut guard = self.inner.lock().await;
            guard
                .client
                .take()
                .ok_or_else(|| "Not connected to DroidBridge Mobile.".to_string())?
        };

        let result = client.get_device_status().await;
        let mut guard = self.inner.lock().await;
        guard.client = Some(client);
        match result {
            Ok(status) => {
                guard.session.device_status = Some(status.clone());
                Ok(status)
            }
            Err(err) => {
                guard.session.last_error = Some(err.clone());
                Err(err)
            }
        }
    }

    pub async fn ping_companion(&self) -> Result<u64, String> {
        let mut client = {
            let mut guard = self.inner.lock().await;
            guard
                .client
                .take()
                .ok_or_else(|| "Not connected to DroidBridge Mobile.".to_string())?
        };

        let result = client.ping().await;
        let mut guard = self.inner.lock().await;
        guard.client = Some(client);
        match result {
            Ok(rtt) => {
                guard.session.last_ping_rtt_ms = Some(rtt);
                Ok(rtt)
            }
            Err(err) => {
                guard.session.last_error = Some(err.clone());
                Err(err)
            }
        }
    }

    pub async fn poll_controller_events(
        &self,
        max_events: u32,
    ) -> Result<droidbridge_protocol::ControllerEventsPayload, String> {
        let mut client = {
            let mut guard = self.inner.lock().await;
            if guard.session.phase != SessionPhase::Connected {
                return Err("Session is not connected.".to_string());
            }
            guard
                .client
                .take()
                .ok_or_else(|| "Not connected to DroidBridge Mobile.".to_string())?
        };
        let res = client.poll_controller_events(max_events).await;
        let mut guard = self.inner.lock().await;
        guard.client = Some(client);
        res
    }

    pub async fn disconnect_session(&self) -> Result<ConnectionSessionInfo, String> {
        let (client, serial, local_port, transport, settings) = {
            let mut guard = self.inner.lock().await;
            let client = guard.client.take();
            let serial = guard.session.device_serial.clone();
            let local_port = guard.session.local_port;
            let transport = guard.session.transport.clone();
            let settings = guard.settings.clone();

            guard.session = ConnectionSessionInfo {
                remote_port: settings.remote_companion_port,
                ..Default::default()
            };
            (client, serial, local_port, transport, settings)
        };

        if let Some(c) = client {
            c.disconnect("user_disconnect").await;
        }

        if matches!(transport, TransportKind::UsbAdb | TransportKind::WifiAdb) {
            if let (Some(serial), Some(port)) = (serial, local_port) {
                if !serial.starts_with("loopback:") {
                    let _ = self.adb.remove_forward(&settings, &serial, port).await;
                }
            }
        }

        Ok(self.get_session_state().await)
    }

    pub async fn sync_session_context(
        &self,
        mirror_active: bool,
        control_active: bool,
    ) {
        let (mut client, transport_str, serial) = {
            let mut guard = self.inner.lock().await;
            if guard.session.phase != SessionPhase::Connected {
                return;
            }
            let Some(c) = guard.client.take() else {
                return;
            };
            let t_str = match guard.session.transport {
                TransportKind::WifiAdb => "wifi-adb",
                TransportKind::WifiTcp => "wifi-tcp",
                TransportKind::UsbAdb => "usb-adb",
            };
            (c, t_str, guard.session.device_serial.clone())
        };

        let res = client
            .send_session_sync(transport_str, mirror_active, control_active, serial.as_deref())
            .await;
        let mut guard = self.inner.lock().await;
        if res.is_ok() {
            guard.client = Some(client);
        }
    }

    async fn set_error_state(&self, message: String) {
        let mut guard = self.inner.lock().await;
        guard.client = None;
        guard.session.phase = SessionPhase::Error;
        guard.session.last_error = Some(message);
    }
}

pub type SharedConnectionState = Arc<ConnectionState<SystemCommandRunner>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::CommandOutput;
    use droidbridge_protocol::{
        decode_raw_envelope, encode_envelope, AuthRequestPayload, AuthSuccessPayload,
        BatteryStatus, DeviceStatusPayload, ErrorPayload, HelloResponsePayload, MessageType,
        PongPayload, ProtocolEnvelope, ProtocolErrorCode, PROTOCOL_VERSION,
    };
    use std::future::Future;
    use std::pin::Pin;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    #[derive(Clone, Default)]
    struct MockRunner {
        calls: Arc<std::sync::Mutex<Vec<Vec<String>>>>,
    }

    impl CommandRunner for MockRunner {
        fn run<'a>(
            &'a self,
            _program: &'a str,
            args: &'a [String],
        ) -> Pin<Box<dyn Future<Output = Result<CommandOutput, String>> + Send + 'a>> {
            let args = args.to_vec();
            Box::pin(async move {
                self.calls.lock().unwrap().push(args);
                Ok(CommandOutput {
                    success: true,
                    stdout: String::new(),
                    stderr: String::new(),
                })
            })
        }
    }

    async fn spawn_mock_companion(pairing_code: &'static str) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let (r, mut w) = socket.into_split();
            let mut reader = BufReader::new(r);
            let mut line = String::new();
            let mut authed = false;

            while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
                let raw = decode_raw_envelope(&line).unwrap();
                line.clear();
                let resp = match raw.message_type {
                    MessageType::Hello => encode_envelope(&ProtocolEnvelope {
                        version: PROTOCOL_VERSION.to_string(),
                        message_type: MessageType::Hello,
                        request_id: raw.request_id,
                        timestamp_ms: 1000,
                        payload: HelloResponsePayload {
                            device_name: "Pixel Test".to_string(),
                            companion_version: "0.1.0".to_string(),
                            protocol_version: PROTOCOL_VERSION.to_string(),
                            requires_auth: true,
                            session_id: "sess-test".to_string(),
                            code_expires_at_ms: 9_999_999_999_999,
                            max_auth_attempts: 5,
                        },
                    })
                    .unwrap(),
                    MessageType::AuthRequest => {
                        let req: AuthRequestPayload = serde_json::from_value(raw.payload).unwrap();
                        if req.pairing_code == pairing_code {
                            authed = true;
                            encode_envelope(&ProtocolEnvelope {
                                version: PROTOCOL_VERSION.to_string(),
                                message_type: MessageType::AuthSuccess,
                                request_id: raw.request_id,
                                timestamp_ms: 1001,
                                payload: AuthSuccessPayload {
                                    session_id: "sess-test".to_string(),
                                    authenticated_at_ms: 1001,
                                    device_name: "Pixel Test".to_string(),
                                },
                            })
                            .unwrap()
                        } else {
                            encode_envelope(&ProtocolEnvelope {
                                version: PROTOCOL_VERSION.to_string(),
                                message_type: MessageType::Error,
                                request_id: raw.request_id,
                                timestamp_ms: 1001,
                                payload: ErrorPayload {
                                    code: ProtocolErrorCode::AuthFailed,
                                    message: "Wrong code".to_string(),
                                    retryable: true,
                                    remaining_attempts: Some(4),
                                },
                            })
                            .unwrap()
                        }
                    }
                    MessageType::GetDeviceStatus => {
                        assert!(authed);
                        encode_envelope(&ProtocolEnvelope {
                            version: PROTOCOL_VERSION.to_string(),
                            message_type: MessageType::DeviceStatus,
                            request_id: raw.request_id,
                            timestamp_ms: 1002,
                            payload: DeviceStatusPayload {
                                device_name: "Pixel Test".to_string(),
                                manufacturer: "Google".to_string(),
                                model: "Pixel 8".to_string(),
                                android_version: "15".to_string(),
                                sdk_int: 35,
                                companion_version: "0.1.0".to_string(),
                                battery: BatteryStatus {
                                    level_percent: 90,
                                    is_charging: true,
                                    charge_source: "usb".to_string(),
                                    temperature_celsius: Some(30.0),
                                },
                                orientation: "portrait".to_string(),
                                session_started_at_ms: 900,
                                local_endpoint: format!("127.0.0.1:{port}"),
                            },
                        })
                        .unwrap()
                    }
                    MessageType::Ping => encode_envelope(&ProtocolEnvelope {
                        version: PROTOCOL_VERSION.to_string(),
                        message_type: MessageType::Pong,
                        request_id: raw.request_id,
                        timestamp_ms: 1003,
                        payload: PongPayload {
                            sent_at_ms: 1000,
                            received_at_ms: 1003,
                        },
                    })
                    .unwrap(),
                    MessageType::Disconnect => break,
                    _ => unreachable!(),
                };
                w.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        port
    }

    #[tokio::test]
    async fn full_usb_pairing_status_and_disconnect_cleanup() {
        let port = spawn_mock_companion("123456").await;
        let runner = MockRunner::default();
        let temp_dir = std::env::temp_dir().join("droidbridge_conn_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let dummy_adb = temp_dir.join("adb.exe");
        std::fs::write(&dummy_adb, b"").unwrap();

        let state = ConnectionState::new(runner.clone());
        state
            .update_settings(DesktopSettings {
                adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
                preferred_local_port: port,
                remote_companion_port: 38271,
                ..Default::default()
            })
            .await;

        let pending = state.begin_usb_connection("SERIAL_TEST".to_string()).await.unwrap();
        assert_eq!(pending.phase, SessionPhase::AwaitingPairing);

        // Wrong pairing code keeps awaiting_pairing and decrements attempts
        let err = state.submit_pairing_code("000000".to_string()).await.unwrap_err();
        assert!(err.contains("AuthFailed"));
        assert_eq!(state.get_session_state().await.phase, SessionPhase::AwaitingPairing);

        // Correct pairing code connects and retrieves device status
        let connected = state.submit_pairing_code("123456".to_string()).await.unwrap();
        assert_eq!(connected.phase, SessionPhase::Connected);
        assert_eq!(connected.device_status.unwrap().model, "Pixel 8");

        // Disconnect removes ADB forward
        let disconnected = state.disconnect_session().await.unwrap();
        assert_eq!(disconnected.phase, SessionPhase::Idle);

        let calls = runner.calls.lock().unwrap();
        assert!(calls.iter().any(|args| args == &vec![
            "-s".to_string(),
            "SERIAL_TEST".to_string(),
            "forward".to_string(),
            "--remove".to_string(),
            format!("tcp:{port}")
        ]));

        let _ = std::fs::remove_file(&dummy_adb);
    }

    #[tokio::test]
    async fn cleans_up_forward_when_companion_not_running_and_supports_reconnect() {
        // Reserve and immediately drop a listener so the port refuses connections
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_port = listener.local_addr().unwrap().port();
        drop(listener);

        let runner = MockRunner::default();
        let temp_dir = std::env::temp_dir().join("droidbridge_conn_test_not_running");
        let _ = std::fs::create_dir_all(&temp_dir);
        let dummy_adb = temp_dir.join("adb.exe");
        std::fs::write(&dummy_adb, b"").unwrap();

        let state = ConnectionState::new(runner.clone());
        state
            .update_settings(DesktopSettings {
                adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
                preferred_local_port: closed_port,
                remote_companion_port: 38271,
                ..Default::default()
            })
            .await;

        let err = state
            .begin_usb_connection("SERIAL_OFF".to_string())
            .await
            .unwrap_err();
        assert!(err.contains("Ensure DroidBridge Mobile is open"));

        // Verify forward --remove was called after connection failure
        {
            let calls = runner.calls.lock().unwrap();
            assert!(calls.iter().any(|args| args == &vec![
                "-s".to_string(),
                "SERIAL_OFF".to_string(),
                "forward".to_string(),
                "--remove".to_string(),
                format!("tcp:{closed_port}")
            ]));
        }

        // Now start a live mock companion and verify clean reconnection
        let live_port = spawn_mock_companion("654321").await;
        state
            .update_settings(DesktopSettings {
                adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
                preferred_local_port: live_port,
                remote_companion_port: 38271,
                ..Default::default()
            })
            .await;

        let pending = state.begin_usb_connection("SERIAL_OFF".to_string()).await.unwrap();
        assert_eq!(pending.phase, SessionPhase::AwaitingPairing);
        let connected = state.submit_pairing_code("654321".to_string()).await.unwrap();
        assert_eq!(connected.phase, SessionPhase::Connected);
        let disconnected = state.disconnect_session().await.unwrap();
        assert_eq!(disconnected.phase, SessionPhase::Idle);

        let _ = std::fs::remove_file(&dummy_adb);
    }

    #[tokio::test]
    async fn expired_pairing_code_cleans_up_adb_forward() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let (r, mut w) = socket.into_split();
            let mut reader = BufReader::new(r);
            let mut line = String::new();
            while reader.read_line(&mut line).await.unwrap_or(0) > 0 {
                let raw = decode_raw_envelope(&line).unwrap();
                line.clear();
                let resp = match raw.message_type {
                    MessageType::Hello => encode_envelope(&ProtocolEnvelope {
                        version: PROTOCOL_VERSION.to_string(),
                        message_type: MessageType::Hello,
                        request_id: raw.request_id,
                        timestamp_ms: 1000,
                        payload: HelloResponsePayload {
                            device_name: "Pixel Exp".to_string(),
                            companion_version: "0.1.0".to_string(),
                            protocol_version: PROTOCOL_VERSION.to_string(),
                            requires_auth: true,
                            session_id: "sess-exp".to_string(),
                            code_expires_at_ms: 1000,
                            max_auth_attempts: 5,
                        },
                    })
                    .unwrap(),
                    MessageType::AuthRequest => encode_envelope(&ProtocolEnvelope {
                        version: PROTOCOL_VERSION.to_string(),
                        message_type: MessageType::Error,
                        request_id: raw.request_id,
                        timestamp_ms: 1001,
                        payload: ErrorPayload {
                            code: ProtocolErrorCode::AuthExpired,
                            message: "Pairing code expired.".to_string(),
                            retryable: false,
                            remaining_attempts: None,
                        },
                    })
                    .unwrap(),
                    _ => break,
                };
                w.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let runner = MockRunner::default();
        let temp_dir = std::env::temp_dir().join("droidbridge_conn_test_exp");
        let _ = std::fs::create_dir_all(&temp_dir);
        let dummy_adb = temp_dir.join("adb.exe");
        std::fs::write(&dummy_adb, b"").unwrap();

        let state = ConnectionState::new(runner.clone());
        state
            .update_settings(DesktopSettings {
                adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
                preferred_local_port: port,
                remote_companion_port: 38271,
                ..Default::default()
            })
            .await;

        state.begin_usb_connection("SERIAL_EXP".to_string()).await.unwrap();
        let err = state.submit_pairing_code("111111".to_string()).await.unwrap_err();
        assert!(err.contains("AuthExpired"));
        assert_eq!(state.get_session_state().await.phase, SessionPhase::Error);

        let calls = runner.calls.lock().unwrap();
        assert!(calls.iter().any(|args| args == &vec![
            "-s".to_string(),
            "SERIAL_EXP".to_string(),
            "forward".to_string(),
            "--remove".to_string(),
            format!("tcp:{port}")
        ]));

        let _ = std::fs::remove_file(&dummy_adb);
    }

    #[tokio::test]
    async fn wireless_adb_serial_uses_wifi_adb_transport_and_cleans_up_forward() {
        let port = spawn_mock_companion("123456").await;
        let runner = MockRunner::default();
        let temp_dir = std::env::temp_dir().join("droidbridge_conn_test_wifi");
        let _ = std::fs::create_dir_all(&temp_dir);
        let dummy_adb = temp_dir.join("adb.exe");
        std::fs::write(&dummy_adb, b"").unwrap();

        let state = ConnectionState::new(runner.clone());
        state
            .update_settings(DesktopSettings {
                adb_path_override: Some(dummy_adb.to_string_lossy().to_string()),
                preferred_local_port: port,
                remote_companion_port: 38271,
                ..Default::default()
            })
            .await;

        let pending = state
            .begin_usb_connection("192.168.1.42:41891".to_string())
            .await
            .unwrap();
        assert_eq!(pending.transport, TransportKind::WifiAdb);

        let connected = state.submit_pairing_code("123456".to_string()).await.unwrap();
        assert_eq!(connected.phase, SessionPhase::Connected);
        assert_eq!(connected.transport, TransportKind::WifiAdb);

        state.sync_session_context(true, true).await;
        let disconnected = state.disconnect_session().await.unwrap();
        assert_eq!(disconnected.phase, SessionPhase::Idle);

        let calls = runner.calls.lock().unwrap();
        assert!(calls.iter().any(|args| args == &vec![
            "-s".to_string(),
            "192.168.1.42:41891".to_string(),
            "forward".to_string(),
            "--remove".to_string(),
            format!("tcp:{port}")
        ]));

        let _ = std::fs::remove_file(&dummy_adb);
    }
}
