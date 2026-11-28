use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const PROTOCOL_VERSION: &str = "1.0";
pub const DEFAULT_COMPANION_PORT: u16 = 38271;
pub const MAX_MESSAGE_BYTES: usize = 65_536;
pub const COMPANION_PACKAGE_ID: &str = "com.droidbridge.mobile";
pub const COMPANION_MAIN_ACTIVITY: &str = "com.droidbridge.mobile.MainActivity";

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("empty protocol frame")]
    EmptyFrame,
    #[error("frame exceeds maximum size of {MAX_MESSAGE_BYTES} bytes")]
    FrameTooLarge,
    #[error("invalid JSON frame: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(String),
    #[error("unexpected payload for message type {0}")]
    PayloadMismatch(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MessageType {
    Hello,
    AuthRequest,
    AuthSuccess,
    GetDeviceStatus,
    DeviceStatus,
    SessionSync,
    Ping,
    Pong,
    PollControllerEvents,
    ControllerEvents,
    Disconnect,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtocolErrorCode {
    UnsupportedVersion,
    InvalidMessage,
    AuthRequired,
    AuthFailed,
    AuthExpired,
    AuthLocked,
    SessionNotActive,
    InternalError,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolEnvelope<T> {
    pub version: String,
    #[serde(rename = "type")]
    pub message_type: MessageType,
    pub request_id: String,
    pub timestamp_ms: u64,
    pub payload: T,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HelloRequestPayload {
    pub client_name: String,
    pub client_version: String,
    pub platform: String,
    pub supported_versions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HelloResponsePayload {
    pub device_name: String,
    pub companion_version: String,
    pub protocol_version: String,
    pub requires_auth: bool,
    pub session_id: String,
    pub code_expires_at_ms: u64,
    pub max_auth_attempts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuthRequestPayload {
    pub pairing_code: String,
    pub client_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionSyncPayload {
    pub transport: String,
    pub mirror_active: bool,
    pub control_active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_serial: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuthSuccessPayload {
    pub session_id: String,
    pub authenticated_at_ms: u64,
    pub device_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GetDeviceStatusPayload {
    pub include_battery: bool,
    pub include_orientation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BatteryStatus {
    pub level_percent: u8,
    pub is_charging: bool,
    pub charge_source: String,
    pub temperature_celsius: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatusPayload {
    pub device_name: String,
    pub manufacturer: String,
    pub model: String,
    pub android_version: String,
    pub sdk_int: u32,
    pub companion_version: String,
    pub battery: BatteryStatus,
    pub orientation: String,
    pub session_started_at_ms: u64,
    pub local_endpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PingPayload {
    pub sent_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PongPayload {
    pub sent_at_ms: u64,
    pub received_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DisconnectPayload {
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PollControllerEventsPayload {
    pub max_events: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ControllerEventsPayload {
    pub devices: Vec<serde_json::Value>,
    pub events: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: ProtocolErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_attempts: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RawEnvelope {
    pub version: String,
    #[serde(rename = "type")]
    pub message_type: MessageType,
    pub request_id: String,
    pub timestamp_ms: u64,
    pub payload: serde_json::Value,
}

pub fn is_compatible_version(version: &str) -> bool {
    let major = version.split('.').next().unwrap_or_default();
    let expected = PROTOCOL_VERSION.split('.').next().unwrap_or_default();
    !major.is_empty() && major == expected
}

pub fn encode_envelope<T: Serialize>(envelope: &ProtocolEnvelope<T>) -> Result<String, ProtocolError> {
    let mut line = serde_json::to_string(envelope)?;
    line.push('\n');
    if line.len() > MAX_MESSAGE_BYTES {
        return Err(ProtocolError::FrameTooLarge);
    }
    Ok(line)
}

pub fn decode_raw_envelope(line: &str) -> Result<RawEnvelope, ProtocolError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(ProtocolError::EmptyFrame);
    }
    if trimmed.len() > MAX_MESSAGE_BYTES {
        return Err(ProtocolError::FrameTooLarge);
    }
    let env: RawEnvelope = serde_json::from_str(trimmed)?;
    if !is_compatible_version(&env.version) {
        return Err(ProtocolError::UnsupportedVersion(env.version));
    }
    Ok(env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_decodes_hello_envelope() {
        let env = ProtocolEnvelope {
            version: PROTOCOL_VERSION.to_string(),
            message_type: MessageType::Hello,
            request_id: "req-1".to_string(),
            timestamp_ms: 1_764_181_680_000,
            payload: HelloRequestPayload {
                client_name: "DroidBridge Desktop".to_string(),
                client_version: "0.1.0".to_string(),
                platform: "windows".to_string(),
                supported_versions: vec!["1.0".to_string()],
            },
        };

        let encoded = encode_envelope(&env).expect("encode should succeed");
        assert!(encoded.ends_with('\n'));

        let raw = decode_raw_envelope(&encoded).expect("decode should succeed");
        assert_eq!(raw.message_type, MessageType::Hello);
        let parsed: HelloRequestPayload = serde_json::from_value(raw.payload).unwrap();
        assert_eq!(parsed, env.payload);
    }

    #[test]
    fn rejects_incompatible_major_version() {
        let bad = r#"{"version":"2.0","type":"PING","requestId":"r1","timestampMs":123,"payload":{"sentAtMs":123}}"#;
        let err = decode_raw_envelope(bad).unwrap_err();
        assert!(matches!(err, ProtocolError::UnsupportedVersion(_)));
    }

    #[test]
    fn decodes_shared_json_fixtures() {
        let raw_fixtures = include_str!("../../fixtures/messages.json");
        let items: Vec<serde_json::Value> = serde_json::from_str(raw_fixtures).unwrap();
        assert!(items.len() >= 8);
        for item in items {
            let line = serde_json::to_string(&item).unwrap();
            let decoded = decode_raw_envelope(&line).expect("fixture must decode");
            assert_eq!(decoded.version, PROTOCOL_VERSION);
        }
    }
}
