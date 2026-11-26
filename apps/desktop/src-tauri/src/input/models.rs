use serde::{Deserialize, Serialize};

pub const CURRENT_PROFILE_VERSION: u32 = 1;
pub const MAX_SIMULTANEOUS_POINTERS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ControlActionType {
    Tap,
    Hold,
    Directional,
    Drag,
    Key,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum InputTriggerKind {
    Key,
    Mouse,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ControlMode {
    Edit,
    Interact,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct InputTrigger {
    pub kind: InputTriggerKind,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirectionKeySet {
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ControlBinding {
    pub id: String,
    pub label: String,
    pub action_type: ControlActionType,
    pub enabled: bool,
    pub trigger: InputTrigger,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub secondary_x: Option<f64>,
    pub secondary_y: Option<f64>,
    pub direction_keys: Option<DirectionKeySet>,
    pub android_keycode: Option<i32>,
    pub drag_duration_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ControlProfile {
    pub id: String,
    pub name: String,
    pub target_app_id: Option<String>,
    pub reference_width: u32,
    pub reference_height: u32,
    pub profile_version: u32,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub bindings: Vec<ControlBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ControlSessionStatus {
    pub active: bool,
    pub mode: ControlMode,
    pub device_serial: Option<String>,
    pub profile_id: Option<String>,
    pub profile_name: Option<String>,
    pub display_width: Option<u32>,
    pub display_height: Option<u32>,
    pub orientation: String,
    pub simultaneous_touch_supported: bool,
    pub max_simultaneous_pointers: usize,
    pub active_pointers: usize,
    pub active_keys: Vec<String>,
    pub mirror_window_focused: bool,
    pub last_error: Option<String>,
}

impl Default for ControlSessionStatus {
    fn default() -> Self {
        Self {
            active: false,
            mode: ControlMode::Edit,
            device_serial: None,
            profile_id: None,
            profile_name: None,
            display_width: None,
            display_height: None,
            orientation: "portrait".to_string(),
            simultaneous_touch_supported: true,
            max_simultaneous_pointers: MAX_SIMULTANEOUS_POINTERS,
            active_pointers: 0,
            active_keys: Vec::new(),
            mirror_window_focused: false,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawInputEvent {
    pub trigger: InputTrigger,
    pub pressed: bool,
}
