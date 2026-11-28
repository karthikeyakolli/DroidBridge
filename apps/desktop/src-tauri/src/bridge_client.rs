use droidbridge_protocol::{
    decode_raw_envelope, encode_envelope, AuthRequestPayload, AuthSuccessPayload,
    ControllerEventsPayload, DeviceStatusPayload, DisconnectPayload, ErrorPayload,
    GetDeviceStatusPayload, HelloRequestPayload, HelloResponsePayload, MessageType, PingPayload,
    PollControllerEventsPayload, PongPayload, ProtocolEnvelope, RawEnvelope, SessionSyncPayload,
    PROTOCOL_VERSION,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::time::timeout;
use uuid::Uuid;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const IO_TIMEOUT: Duration = Duration::from_secs(5);

pub struct BridgeClient {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl BridgeClient {
    pub async fn connect(host: &str, port: u16) -> Result<Self, String> {
        let addr = format!("{host}:{port}");
        let stream = timeout(CONNECT_TIMEOUT, TcpStream::connect(&addr))
            .await
            .map_err(|_| format!("Connection timed out while connecting to {addr}"))?
            .map_err(|e| format!("Could not reach DroidBridge Mobile at {addr}: {e}"))?;

        let (read_half, write_half) = stream.into_split();
        Ok(Self {
            reader: BufReader::new(read_half),
            writer: write_half,
        })
    }

    async fn send_and_receive<T: serde::Serialize>(
        &mut self,
        message_type: MessageType,
        payload: T,
    ) -> Result<RawEnvelope, String> {
        let request_id = Uuid::new_v4().to_string();
        let envelope = ProtocolEnvelope {
            version: PROTOCOL_VERSION.to_string(),
            message_type,
            request_id: request_id.clone(),
            timestamp_ms: now_ms(),
            payload,
        };
        let encoded = encode_envelope(&envelope).map_err(|e| e.to_string())?;

        timeout(IO_TIMEOUT, self.writer.write_all(encoded.as_bytes()))
            .await
            .map_err(|_| "Timed out writing to DroidBridge Mobile".to_string())?
            .map_err(|e| format!("Failed writing to DroidBridge Mobile: {e}"))?;

        timeout(IO_TIMEOUT, self.writer.flush())
            .await
            .map_err(|_| "Timed out flushing socket".to_string())?
            .map_err(|e| format!("Socket flush error: {e}"))?;

        let mut line = String::new();
        let bytes = timeout(IO_TIMEOUT, self.reader.read_line(&mut line))
            .await
            .map_err(|_| "Timed out waiting for companion response".to_string())?
            .map_err(|e| format!("Socket read error: {e}"))?;

        if bytes == 0 {
            return Err("Companion closed the connection unexpectedly.".to_string());
        }

        let raw = decode_raw_envelope(&line).map_err(|e| e.to_string())?;
        if raw.message_type == MessageType::Error {
            let err_payload: ErrorPayload = serde_json::from_value(raw.payload)
                .map_err(|e| format!("Malformed protocol error payload: {e}"))?;
            return Err(format!("{:?}: {}", err_payload.code, err_payload.message));
        }

        if raw.request_id != request_id {
            return Err(format!(
                "Protocol requestId mismatch (expected {request_id}, got {})",
                raw.request_id
            ));
        }
        Ok(raw)
    }

    pub async fn hello(&mut self) -> Result<HelloResponsePayload, String> {
        let raw = self
            .send_and_receive(
                MessageType::Hello,
                HelloRequestPayload {
                    client_name: "DroidBridge Desktop".to_string(),
                    client_version: env!("CARGO_PKG_VERSION").to_string(),
                    platform: std::env::consts::OS.to_string(),
                    supported_versions: vec![PROTOCOL_VERSION.to_string()],
                },
            )
            .await?;

        if raw.message_type != MessageType::Hello {
            return Err(format!("Expected HELLO response, got {:?}", raw.message_type));
        }
        serde_json::from_value(raw.payload)
            .map_err(|e| format!("Invalid HELLO payload: {e}"))
    }

    pub async fn authenticate(
        &mut self,
        pairing_code: &str,
        transport: Option<&str>,
    ) -> Result<AuthSuccessPayload, String> {
        let raw = self
            .send_and_receive(
                MessageType::AuthRequest,
                AuthRequestPayload {
                    pairing_code: pairing_code.trim().to_string(),
                    client_name: "DroidBridge Desktop".to_string(),
                    transport: transport.map(ToString::to_string),
                },
            )
            .await?;

        if raw.message_type != MessageType::AuthSuccess {
            return Err(format!(
                "Expected AUTH_SUCCESS response, got {:?}",
                raw.message_type
            ));
        }
        serde_json::from_value(raw.payload)
            .map_err(|e| format!("Invalid AUTH_SUCCESS payload: {e}"))
    }

    pub async fn send_session_sync(
        &mut self,
        transport: &str,
        mirror_active: bool,
        control_active: bool,
        device_serial: Option<&str>,
    ) -> Result<(), String> {
        let envelope = ProtocolEnvelope {
            version: PROTOCOL_VERSION.to_string(),
            message_type: MessageType::SessionSync,
            request_id: Uuid::new_v4().to_string(),
            timestamp_ms: now_ms(),
            payload: SessionSyncPayload {
                transport: transport.to_string(),
                mirror_active,
                control_active,
                device_serial: device_serial.map(ToString::to_string),
            },
        };
        let encoded = encode_envelope(&envelope).map_err(|e| e.to_string())?;
        timeout(IO_TIMEOUT, self.writer.write_all(encoded.as_bytes()))
            .await
            .map_err(|_| "Timed out sending session sync".to_string())?
            .map_err(|e| format!("Failed sending session sync: {e}"))?;
        let _ = timeout(IO_TIMEOUT, self.writer.flush()).await;
        Ok(())
    }

    pub async fn get_device_status(&mut self) -> Result<DeviceStatusPayload, String> {
        let raw = self
            .send_and_receive(
                MessageType::GetDeviceStatus,
                GetDeviceStatusPayload {
                    include_battery: true,
                    include_orientation: true,
                },
            )
            .await?;

        if raw.message_type != MessageType::DeviceStatus {
            return Err(format!(
                "Expected DEVICE_STATUS response, got {:?}",
                raw.message_type
            ));
        }
        serde_json::from_value(raw.payload)
            .map_err(|e| format!("Invalid DEVICE_STATUS payload: {e}"))
    }

    pub async fn ping(&mut self) -> Result<u64, String> {
        let sent_at = now_ms();
        let raw = self
            .send_and_receive(MessageType::Ping, PingPayload { sent_at_ms: sent_at })
            .await?;

        if raw.message_type != MessageType::Pong {
            return Err(format!("Expected PONG response, got {:?}", raw.message_type));
        }
        let pong: PongPayload = serde_json::from_value(raw.payload)
            .map_err(|e| format!("Invalid PONG payload: {e}"))?;
        let finished = now_ms();
        Ok(finished.saturating_sub(pong.sent_at_ms))
    }

    pub async fn poll_controller_events(
        &mut self,
        max_events: u32,
    ) -> Result<ControllerEventsPayload, String> {
        let raw = self
            .send_and_receive(
                MessageType::PollControllerEvents,
                PollControllerEventsPayload { max_events },
            )
            .await?;
        if raw.message_type != MessageType::ControllerEvents {
            return Err(format!(
                "Expected CONTROLLER_EVENTS response, got {:?}",
                raw.message_type
            ));
        }
        serde_json::from_value(raw.payload)
            .map_err(|e| format!("Invalid CONTROLLER_EVENTS payload: {e}"))
    }

    pub async fn disconnect(mut self, reason: &str) {
        let envelope = ProtocolEnvelope {
            version: PROTOCOL_VERSION.to_string(),
            message_type: MessageType::Disconnect,
            request_id: Uuid::new_v4().to_string(),
            timestamp_ms: now_ms(),
            payload: DisconnectPayload {
                reason: reason.to_string(),
            },
        };
        if let Ok(encoded) = encode_envelope(&envelope) {
            let _ = timeout(Duration::from_secs(1), self.writer.write_all(encoded.as_bytes())).await;
            let _ = timeout(Duration::from_secs(1), self.writer.shutdown()).await;
        }
    }
}
