//! Versioned, typed IPC protocol between the DroidBridge Main Dashboard and
//! the independent DroidBridge Player window.

use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use tokio::sync::Mutex;

pub const PLAYER_IPC_PROTOCOL_VERSION: u32 = 1;
const MAX_SEEN_MESSAGE_IDS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerLifecyclePhase {
    Closed,
    Starting,
    Running,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerManagerStatus {
    pub phase: PlayerLifecyclePhase,
    pub window_open: bool,
    pub session_id: Option<String>,
    pub device_serial: Option<String>,
    pub ws_port: Option<u16>,
    pub fullscreen: bool,
    pub always_on_top: bool,
    pub last_error: Option<String>,
    pub last_fps: f64,
    pub rendered_frames: u64,
}

impl Default for PlayerManagerStatus {
    fn default() -> Self {
        Self {
            phase: PlayerLifecyclePhase::Closed,
            window_open: false,
            session_id: None,
            device_serial: None,
            ws_port: None,
            fullscreen: false,
            always_on_top: false,
            last_error: None,
            last_fps: 0.0,
            rendered_frames: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DashboardToPlayerCommandKind {
    PlayerStart,
    PlayerClose,
    PlayerRestart,
    PlayerFullscreen,
    PlayerExitFullscreen,
    PlayerSetQuality,
    PlayerSetOverlayVisibility,
    PlayerSetOverlayOpacity,
    PlayerSelectProfile,
    PlayerSessionAvailable,
    PlayerSessionEnded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlayerToDashboardEventKind {
    PlayerReady,
    PlayerClosed,
    PlayerError,
    PlayerStatus,
    PlayerRenderingStatus,
    PlayerFpsReport,
    PlayerProfileChanged,
    PlayerInputEvent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardToPlayerMessage {
    pub version: u32,
    pub message_id: String,
    pub session_id: String,
    pub kind: DashboardToPlayerCommandKind,
    pub timestamp_ms: u64,
    #[serde(default)]
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerToDashboardMessage {
    pub version: u32,
    pub message_id: String,
    pub session_id: String,
    pub kind: PlayerToDashboardEventKind,
    pub timestamp_ms: u64,
    #[serde(default)]
    pub payload: serde_json::Value,
}

#[derive(Debug, Default)]
pub struct MessageDeduplicator {
    seen: HashSet<String>,
    order: VecDeque<String>,
}

impl MessageDeduplicator {
    pub fn check_and_record(&mut self, message_id: &str) -> bool {
        if message_id.trim().is_empty() {
            return false;
        }
        if self.seen.contains(message_id) {
            return false;
        }
        if self.order.len() >= MAX_SEEN_MESSAGE_IDS {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        let id = message_id.to_string();
        self.seen.insert(id.clone());
        self.order.push_back(id);
        true
    }
}

pub fn validate_dashboard_command(msg: &DashboardToPlayerMessage) -> Result<(), String> {
    if msg.version != PLAYER_IPC_PROTOCOL_VERSION {
        return Err(format!(
            "Unsupported Player IPC protocol version {} (expected {}).",
            msg.version, PLAYER_IPC_PROTOCOL_VERSION
        ));
    }
    if msg.message_id.trim().is_empty() {
        return Err("Player IPC message_id cannot be empty.".to_string());
    }
    if msg.session_id.trim().is_empty() {
        return Err("Player IPC session_id cannot be empty.".to_string());
    }
    Ok(())
}

pub fn validate_player_event(msg: &PlayerToDashboardMessage) -> Result<(), String> {
    if msg.version != PLAYER_IPC_PROTOCOL_VERSION {
        return Err(format!(
            "Unsupported Player IPC protocol version {} (expected {}).",
            msg.version, PLAYER_IPC_PROTOCOL_VERSION
        ));
    }
    if msg.message_id.trim().is_empty() {
        return Err("Player IPC message_id cannot be empty.".to_string());
    }
    if msg.session_id.trim().is_empty() {
        return Err("Player IPC session_id cannot be empty.".to_string());
    }
    Ok(())
}

#[derive(Debug, Default)]
pub struct PlayerIpcCoordinator {
    pub status: PlayerManagerStatus,
    pub dedup: MessageDeduplicator,
}

pub type SharedPlayerCoordinator = Arc<Mutex<PlayerIpcCoordinator>>;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_protocol_version_and_required_fields() {
        let valid = DashboardToPlayerMessage {
            version: PLAYER_IPC_PROTOCOL_VERSION,
            message_id: "msg-1".to_string(),
            session_id: "sess-1".to_string(),
            kind: DashboardToPlayerCommandKind::PlayerStart,
            timestamp_ms: 1000,
            payload: serde_json::json!({}),
        };
        assert!(validate_dashboard_command(&valid).is_ok());

        let bad_ver = DashboardToPlayerMessage {
            version: 99,
            ..valid.clone()
        };
        assert!(validate_dashboard_command(&bad_ver).is_err());

        let empty_sess = DashboardToPlayerMessage {
            session_id: "   ".to_string(),
            ..valid.clone()
        };
        assert!(validate_dashboard_command(&empty_sess).is_err());

        let empty_id = DashboardToPlayerMessage {
            message_id: "".to_string(),
            ..valid
        };
        assert!(validate_dashboard_command(&empty_id).is_err());
    }

    #[test]
    fn deduplicates_repeated_message_ids() {
        let mut dedup = MessageDeduplicator::default();
        assert!(dedup.check_and_record("cmd-1"));
        assert!(!dedup.check_and_record("cmd-1"));
        assert!(dedup.check_and_record("cmd-2"));
        assert!(!dedup.check_and_record(""));
    }

    #[test]
    fn validates_player_to_dashboard_events() {
        let ev = PlayerToDashboardMessage {
            version: PLAYER_IPC_PROTOCOL_VERSION,
            message_id: "ev-1".to_string(),
            session_id: "sess-1".to_string(),
            kind: PlayerToDashboardEventKind::PlayerReady,
            timestamp_ms: 1234,
            payload: serde_json::json!({ "wsPort": 50001 }),
        };
        assert!(validate_player_event(&ev).is_ok());

        let bad = PlayerToDashboardMessage {
            version: 0,
            ..ev
        };
        assert!(validate_player_event(&bad).is_err());
    }
}
