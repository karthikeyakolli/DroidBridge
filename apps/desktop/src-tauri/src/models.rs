use droidbridge_protocol::{DeviceStatusPayload, DEFAULT_COMPANION_PORT};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TransportKind {
    UsbAdb,
    WifiAdb,
    WifiTcp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AdbDeviceState {
    Device,
    Unauthorized,
    Offline,
    Bootloader,
    Recovery,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AdbDevice {
    pub serial: String,
    pub state: AdbDeviceState,
    pub model: Option<String>,
    pub product: Option<String>,
    pub device_name: Option<String>,
    pub transport_id: Option<String>,
    pub companion_installed: bool,
    pub companion_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AdbEnvironmentStatus {
    pub available: bool,
    pub executable_path: Option<String>,
    pub version: Option<String>,
    pub bundled_apk_path: Option<String>,
    pub bundled_apk_exists: bool,
    pub error: Option<String>,
    pub install_guidance: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionPhase {
    Idle,
    Discovering,
    Forwarding,
    Connecting,
    AwaitingPairing,
    Authenticating,
    Connected,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSessionInfo {
    pub phase: SessionPhase,
    pub transport: TransportKind,
    pub device_serial: Option<String>,
    pub local_port: Option<u16>,
    pub remote_port: u16,
    pub session_id: Option<String>,
    pub connected_at_ms: Option<u64>,
    pub last_ping_rtt_ms: Option<u64>,
    pub remaining_auth_attempts: Option<u32>,
    pub device_status: Option<DeviceStatusPayload>,
    pub last_error: Option<String>,
}

impl Default for ConnectionSessionInfo {
    fn default() -> Self {
        Self {
            phase: SessionPhase::Idle,
            transport: TransportKind::UsbAdb,
            device_serial: None,
            local_port: None,
            remote_port: DEFAULT_COMPANION_PORT,
            session_id: None,
            connected_at_ms: None,
            last_ping_rtt_ms: None,
            remaining_auth_attempts: None,
            device_status: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSettings {
    pub adb_path_override: Option<String>,
    pub preferred_local_port: u16,
    pub remote_companion_port: u16,
    pub auto_refresh_devices: bool,
    pub refresh_interval_seconds: u32,
    pub companion_apk_path_override: Option<String>,
    #[serde(default)]
    pub scrcpy_path_override: Option<String>,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            adb_path_override: None,
            preferred_local_port: DEFAULT_COMPANION_PORT,
            remote_companion_port: DEFAULT_COMPANION_PORT,
            auto_refresh_devices: true,
            refresh_interval_seconds: 4,
            companion_apk_path_override: None,
            scrcpy_path_override: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MirrorPhase {
    Idle,
    Starting,
    Streaming,
    Stopping,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MirrorConfig {
    pub max_size: u32,
    pub max_fps: u32,
    pub video_bit_rate: String,
    pub fullscreen: bool,
}

impl Default for MirrorConfig {
    fn default() -> Self {
        Self {
            max_size: 1280,
            max_fps: 30,
            video_bit_rate: "4M".to_string(),
            fullscreen: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MirrorEnvironmentStatus {
    pub available: bool,
    pub scrcpy_version: Option<String>,
    pub executable_path: Option<String>,
    pub bundle_directory: Option<String>,
    pub missing_dependencies: Vec<String>,
    pub license_present: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MirrorSessionInfo {
    pub phase: MirrorPhase,
    pub device_serial: Option<String>,
    pub transport: TransportKind,
    pub config: MirrorConfig,
    pub pid: Option<u32>,
    pub window_found: bool,
    pub fullscreen: bool,
    pub stream_width: Option<u32>,
    pub stream_height: Option<u32>,
    pub orientation: String,
    pub started_at_ms: Option<u64>,
    pub last_error: Option<String>,
    pub recent_logs: Vec<String>,
}

impl Default for MirrorSessionInfo {
    fn default() -> Self {
        Self {
            phase: MirrorPhase::Idle,
            device_serial: None,
            transport: TransportKind::UsbAdb,
            config: MirrorConfig::default(),
            pid: None,
            window_found: false,
            fullscreen: false,
            stream_width: None,
            stream_height: None,
            orientation: "unknown".to_string(),
            started_at_ms: None,
            last_error: None,
            recent_logs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WirelessPhase {
    Disconnected,
    Discovering,
    PairingRequired,
    Pairing,
    Connecting,
    Connected,
    Reconnecting,
    AuthorizationRequired,
    ConnectionFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WirelessMdnsService {
    pub instance_name: String,
    pub service_type: String,
    pub host: String,
    pub port: u16,
    pub address: String,
    pub is_pairing_service: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WirelessStateInfo {
    pub phase: WirelessPhase,
    pub selected_transport: String,
    pub mdns_supported: bool,
    pub mdns_message: Option<String>,
    pub discovered_services: Vec<WirelessMdnsService>,
    pub active_serial: Option<String>,
    pub active_host: Option<String>,
    pub active_port: Option<u16>,
    pub legacy_tcpip_active: bool,
    pub last_error: Option<String>,
    pub troubleshooting_hint: Option<String>,
}

impl Default for WirelessStateInfo {
    fn default() -> Self {
        Self {
            phase: WirelessPhase::Disconnected,
            selected_transport: "usb".to_string(),
            mdns_supported: false,
            mdns_message: None,
            discovered_services: Vec::new(),
            active_serial: None,
            active_host: None,
            active_port: None,
            legacy_tcpip_active: false,
            last_error: None,
            troubleshooting_hint: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KnownDevicePreference {
    pub serial: String,
    pub label: String,
    pub preferred_transport: TransportKind,
    pub last_host: Option<String>,
    pub last_port: Option<u16>,
    pub last_connected_at_ms: u64,
}
