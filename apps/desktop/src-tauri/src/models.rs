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

fn default_theme() -> String {
    "dark".to_string()
}

fn default_true() -> bool {
    true
}

fn default_overlay_opacity() -> f64 {
    0.78
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub reduced_visual_effects: bool,
    #[serde(default = "default_true")]
    pub show_overlays: bool,
    #[serde(default = "default_overlay_opacity")]
    pub overlay_opacity: f64,
    #[serde(default = "default_true")]
    pub player_sidebar_open: bool,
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
            theme: default_theme(),
            reduced_visual_effects: false,
            show_overlays: true,
            overlay_opacity: default_overlay_opacity(),
            player_sidebar_open: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MirrorPhase {
    Idle,
    Discovering,
    Connecting,
    Starting,
    ReceivingVideo,
    Streaming,
    Reconnecting,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PipelineMetrics {
    pub bytes_received: u64,
    pub bitrate_kbps: u64,
    pub avg_packet_interval_us: u64,
    pub max_packet_interval_us: u64,
    pub packet_delays_over_100ms: u64,
    pub packets_submitted: u64,
    pub avg_decode_us: u64,
    pub max_decode_us: u64,
    pub decoder_errors: u64,
    pub resolution_changes: u64,
    pub last_reset_duration_us: u64,
    pub ws_frames_serialized: u64,
    pub ws_frames_sent: u64,
    pub ws_bytes_sent: u64,
    pub ws_coalesced_frames: u64,
    pub ws_errors: u64,
    pub ws_queue_depth: u64,
    pub avg_ws_send_us: u64,
    pub max_ws_send_us: u64,
    pub avg_frame_interval_us: u64,
    pub p50_frame_interval_us: u64,
    pub p95_frame_interval_us: u64,
    pub max_frame_interval_us: u64,
    pub last_orientation_transition_us: u64,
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
    #[serde(default)]
    pub ws_port: Option<u16>,
    #[serde(default)]
    pub packets_received: u64,
    #[serde(default)]
    pub frames_decoded: u64,
    #[serde(default)]
    pub non_black_frames: u64,
    #[serde(default)]
    pub decoder_name: Option<String>,
    #[serde(default)]
    pub diagnostic_reason: Option<String>,
    #[serde(default)]
    pub pipeline_metrics: PipelineMetrics,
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
            ws_port: None,
            packets_received: 0,
            frames_decoded: 0,
            non_black_frames: 0,
            decoder_name: None,
            diagnostic_reason: None,
            pipeline_metrics: PipelineMetrics::default(),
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
