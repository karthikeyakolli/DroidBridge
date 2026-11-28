use crate::input::config_store::InputConfigStore;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

pub const DEFAULT_AXIS_DEADZONE: f64 = 0.12;
pub const DEFAULT_TRIGGER_DEADZONE: f64 = 0.05;
pub const DEFAULT_SENSITIVITY: f64 = 1.0;
const MAX_SEEN_EVENT_IDS: usize = 512;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputSourceKind {
    WindowsKeyboard,
    WindowsMouse,
    WindowsGamepad,
    AndroidGamepad,
    PhoneController,
    VirtualOverlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputTransportKind {
    Local,
    Usb,
    Wifi,
    Bluetooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputDeviceConnectionState {
    Connected,
    Disconnected,
    Reconnecting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDeviceCapabilities {
    pub buttons: bool,
    pub axes: bool,
    pub triggers: bool,
    pub dpad: bool,
    pub touch: bool,
    pub max_pointers: usize,
}

impl Default for InputDeviceCapabilities {
    fn default() -> Self {
        Self {
            buttons: true,
            axes: false,
            triggers: false,
            dpad: false,
            touch: false,
            max_pointers: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDeviceInfo {
    pub device_id: String,
    pub name: String,
    pub source: InputSourceKind,
    pub transport: InputTransportKind,
    pub state: InputDeviceConnectionState,
    pub capabilities: InputDeviceCapabilities,
    pub active_profile_id: Option<String>,
    pub deadzone: f64,
    pub sensitivity: f64,
    pub last_seen_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDevicePreference {
    pub device_id: String,
    pub name: String,
    pub source: InputSourceKind,
    pub active_profile_id: Option<String>,
    pub deadzone: f64,
    pub sensitivity: f64,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnifiedEventPayload {
    Button {
        control: String,
        pressed: bool,
    },
    Axis {
        control: String,
        value: f64,
    },
    Trigger {
        control: String,
        value: f64,
    },
    Dpad {
        up: bool,
        down: bool,
        left: bool,
        right: bool,
    },
    Touch {
        x: f64,
        y: f64,
        action: String,
        pointer_id: Option<i64>,
    },
    DeviceState {
        state: InputDeviceConnectionState,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedInputEvent {
    pub event_id: Option<String>,
    pub device_id: String,
    pub source: InputSourceKind,
    pub timestamp_ms: u64,
    pub payload: UnifiedEventPayload,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerMappingTargetKind {
    AndroidKey,
    TouchTap,
    TouchHold,
    AnalogStick,
    TriggerTouch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerControlMapping {
    pub control: String,
    pub target_kind: ControllerMappingTargetKind,
    pub android_keycode: Option<i32>,
    pub norm_x: Option<f64>,
    pub norm_y: Option<f64>,
    pub radius: Option<f64>,
    pub enabled: bool,
}

pub const CURRENT_CONTROLLER_SCHEMA_VERSION: u32 = 1;

fn default_category() -> String {
    "classic".to_string()
}

fn default_schema_version() -> u32 {
    CURRENT_CONTROLLER_SCHEMA_VERSION
}

fn default_trigger_threshold() -> f64 {
    0.15
}

fn default_one() -> f64 {
    1.0
}

fn default_true_val() -> bool {
    true
}

fn default_overlay_opacity_val() -> f64 {
    0.78
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerMappingConfig {
    pub id: String,
    pub name: String,
    pub preset_kind: String,
    #[serde(default = "default_category")]
    pub category: String,
    pub device_id: Option<String>,
    pub target_app_id: Option<String>,
    pub deadzone: f64,
    pub sensitivity: f64,
    #[serde(default)]
    pub invert_left_y: bool,
    #[serde(default)]
    pub invert_right_y: bool,
    #[serde(default = "default_trigger_threshold")]
    pub trigger_threshold: f64,
    #[serde(default = "default_one")]
    pub mouse_sensitivity: f64,
    #[serde(default = "default_true_val")]
    pub show_overlays: bool,
    #[serde(default = "default_overlay_opacity_val")]
    pub overlay_opacity: f64,
    #[serde(default)]
    pub touch_layout_profile_id: Option<String>,
    #[serde(default)]
    pub priority: i32,
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub created_at_ms: u64,
    pub mappings: Vec<ControllerControlMapping>,
    pub updated_at_ms: u64,
}

impl Default for ControllerMappingConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            preset_kind: "custom".to_string(),
            category: default_category(),
            device_id: None,
            target_app_id: None,
            deadzone: DEFAULT_AXIS_DEADZONE,
            sensitivity: DEFAULT_SENSITIVITY,
            invert_left_y: false,
            invert_right_y: false,
            trigger_threshold: default_trigger_threshold(),
            mouse_sensitivity: 1.0,
            show_overlays: true,
            overlay_opacity: default_overlay_opacity_val(),
            touch_layout_profile_id: None,
            priority: 0,
            schema_version: CURRENT_CONTROLLER_SCHEMA_VERSION,
            created_at_ms: 0,
            mappings: Vec::new(),
            updated_at_ms: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MappingValidationResult {
    pub valid: bool,
    pub conflicts: Vec<String>,
    pub errors: Vec<String>,
}

pub fn validate_controller_mapping(cfg: &ControllerMappingConfig) -> MappingValidationResult {
    let mut errors = Vec::new();
    let mut conflicts = Vec::new();

    if cfg.id.trim().is_empty() {
        errors.push("Profile ID cannot be empty.".to_string());
    }
    if cfg.name.trim().is_empty() {
        errors.push("Profile name cannot be empty.".to_string());
    }
    if cfg.schema_version == 0 || cfg.schema_version > CURRENT_CONTROLLER_SCHEMA_VERSION {
        errors.push(format!(
            "Unsupported controller profile schemaVersion {}.",
            cfg.schema_version
        ));
    }
    if !cfg.deadzone.is_finite() || !(0.0..=0.9).contains(&cfg.deadzone) {
        errors.push("Deadzone must be between 0.0 and 0.9.".to_string());
    }
    if !cfg.sensitivity.is_finite() || !(0.1..=4.0).contains(&cfg.sensitivity) {
        errors.push("Sensitivity must be between 0.1 and 4.0.".to_string());
    }
    if !cfg.trigger_threshold.is_finite() || !(0.01..=0.95).contains(&cfg.trigger_threshold) {
        errors.push("Trigger threshold must be between 0.01 and 0.95.".to_string());
    }

    let mut seen_controls: HashMap<String, usize> = HashMap::new();
    for (idx, m) in cfg.mappings.iter().enumerate() {
        if !m.enabled {
            continue;
        }
        if m.control.trim().is_empty() {
            errors.push(format!("Mapping rule #{} has an empty control name.", idx + 1));
        }
        if let Some(prev_idx) = seen_controls.insert(m.control.clone(), idx) {
            conflicts.push(format!(
                "Control `{}` is assigned multiple times (rules #{} and #{}).",
                m.control,
                prev_idx + 1,
                idx + 1
            ));
        }
        if matches!(
            m.target_kind,
            ControllerMappingTargetKind::TouchTap
                | ControllerMappingTargetKind::TouchHold
                | ControllerMappingTargetKind::AnalogStick
                | ControllerMappingTargetKind::TriggerTouch
        ) {
            if let (Some(nx), Some(ny)) = (m.norm_x, m.norm_y) {
                if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
                    errors.push(format!(
                        "Touch coordinates for `{}` must be within 0.0..=1.0.",
                        m.control
                    ));
                }
            }
        }
    }

    MappingValidationResult {
        valid: errors.is_empty(),
        conflicts,
        errors,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedDispatchResult {
    pub accepted: bool,
    pub deduplicated: bool,
    pub device_id: String,
    pub source: InputSourceKind,
    pub normalized_value: Option<f64>,
    pub pressed: Option<bool>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedInputSummary {
    pub total_devices: usize,
    pub connected_devices: usize,
    pub total_events_processed: u64,
    pub deduplicated_events: u64,
    pub rejected_events: u64,
    pub devices: Vec<InputDeviceInfo>,
}

/// Normalizes a symmetric analog axis value in `-1.0..=1.0`, applying deadzone
/// and sensitivity scaling while clamping output to `[-1.0, 1.0]`.
pub fn normalize_axis(raw: f64, deadzone: f64, sensitivity: f64) -> f64 {
    if !raw.is_finite() {
        return 0.0;
    }
    let clamped = raw.clamp(-1.0, 1.0);
    let dz = if deadzone.is_finite() {
        deadzone.clamp(0.0, 0.9)
    } else {
        DEFAULT_AXIS_DEADZONE
    };
    let abs_v = clamped.abs();
    if abs_v <= dz {
        return 0.0;
    }
    let rescaled = (abs_v - dz) / (1.0 - dz);
    let sens = if sensitivity.is_finite() {
        sensitivity.clamp(0.1, 4.0)
    } else {
        DEFAULT_SENSITIVITY
    };
    (rescaled * sens).clamp(0.0, 1.0) * clamped.signum()
}

/// Normalizes a unipolar trigger value in `0.0..=1.0` with deadzone removal.
pub fn normalize_trigger(raw: f64, deadzone: f64) -> f64 {
    if !raw.is_finite() {
        return 0.0;
    }
    let clamped = raw.clamp(0.0, 1.0);
    let dz = if deadzone.is_finite() {
        deadzone.clamp(0.0, 0.9)
    } else {
        DEFAULT_TRIGGER_DEADZONE
    };
    if clamped <= dz {
        return 0.0;
    }
    ((clamped - dz) / (1.0 - dz)).clamp(0.0, 1.0)
}

#[derive(Debug, Default)]
struct DeviceRuntimeState {
    pressed_buttons: HashMap<String, bool>,
    axis_values: HashMap<String, f64>,
    trigger_values: HashMap<String, f64>,
}

struct UnifiedInputInner {
    store: Arc<InputConfigStore>,
    devices: HashMap<String, InputDeviceInfo>,
    runtime_states: HashMap<String, DeviceRuntimeState>,
    seen_event_ids: HashSet<String>,
    seen_event_order: VecDeque<String>,
    total_events_processed: u64,
    deduplicated_events: u64,
    rejected_events: u64,
}

pub struct UnifiedInputManager {
    inner: Mutex<UnifiedInputInner>,
}

impl UnifiedInputManager {
    pub fn with_store(store: Arc<InputConfigStore>) -> Self {
        Self {
            inner: Mutex::new(UnifiedInputInner {
                store,
                devices: HashMap::new(),
                runtime_states: HashMap::new(),
                seen_event_ids: HashSet::new(),
                seen_event_order: VecDeque::new(),
                total_events_processed: 0,
                deduplicated_events: 0,
                rejected_events: 0,
            }),
        }
    }

    /// Registers a new device or reconnects an existing one, hydrating any
    /// persisted deadzone, sensitivity, and profile preferences from SQLite.
    pub async fn register_device(&self, mut info: InputDeviceInfo) -> Result<InputDeviceInfo, String> {
        if info.device_id.trim().is_empty() {
            return Err("device_id cannot be empty.".to_string());
        }
        let mut inner = self.inner.lock().await;

        if let Ok(Some(pref)) = inner.store.get_input_device_preference(&info.device_id) {
            info.deadzone = pref.deadzone;
            info.sensitivity = pref.sensitivity;
            if pref.active_profile_id.is_some() {
                info.active_profile_id = pref.active_profile_id;
            }
        }

        info.state = InputDeviceConnectionState::Connected;
        info.last_seen_ms = now_ms();
        info.deadzone = info.deadzone.clamp(0.0, 0.9);
        info.sensitivity = info.sensitivity.clamp(0.1, 4.0);

        inner.devices.insert(info.device_id.clone(), info.clone());
        inner
            .runtime_states
            .entry(info.device_id.clone())
            .or_default();
        Ok(info)
    }

    /// Clears active pressed/axis/trigger runtime state for `device_id`
    /// without marking the device disconnected.
    pub async fn reset_device_runtime_state(&self, device_id: &str) {
        let mut inner = self.inner.lock().await;
        inner.runtime_states.remove(device_id);
    }

    /// Marks a device as disconnected and resets its active button/axis/trigger
    /// states so no stuck inputs remain.
    pub async fn disconnect_device(&self, device_id: &str) -> Result<Option<InputDeviceInfo>, String> {
        let mut inner = self.inner.lock().await;
        inner.runtime_states.remove(device_id);
        if let Some(dev) = inner.devices.get_mut(device_id) {
            dev.state = InputDeviceConnectionState::Disconnected;
            dev.last_seen_ms = now_ms();
            return Ok(Some(dev.clone()));
        }
        Ok(None)
    }

    /// Removes a device completely from the active registry.
    pub async fn remove_device(&self, device_id: &str) -> bool {
        let mut inner = self.inner.lock().await;
        inner.runtime_states.remove(device_id);
        inner.devices.remove(device_id).is_some()
    }

    pub async fn list_devices(&self) -> Vec<InputDeviceInfo> {
        let inner = self.inner.lock().await;
        let mut list: Vec<InputDeviceInfo> = inner.devices.values().cloned().collect();
        list.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        list
    }

    pub async fn get_summary(&self) -> UnifiedInputSummary {
        let inner = self.inner.lock().await;
        let mut devices: Vec<InputDeviceInfo> = inner.devices.values().cloned().collect();
        devices.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        let connected_devices = devices
            .iter()
            .filter(|d| d.state == InputDeviceConnectionState::Connected)
            .count();
        UnifiedInputSummary {
            total_devices: devices.len(),
            connected_devices,
            total_events_processed: inner.total_events_processed,
            deduplicated_events: inner.deduplicated_events,
            rejected_events: inner.rejected_events,
            devices,
        }
    }

    pub async fn update_device_preferences(
        &self,
        device_id: &str,
        deadzone: f64,
        sensitivity: f64,
        active_profile_id: Option<String>,
    ) -> Result<InputDevicePreference, String> {
        let mut inner = self.inner.lock().await;
        let clamped_dz = deadzone.clamp(0.0, 0.9);
        let clamped_sens = sensitivity.clamp(0.1, 4.0);
        let (name, source) = if let Some(dev) = inner.devices.get_mut(device_id) {
            dev.deadzone = clamped_dz;
            dev.sensitivity = clamped_sens;
            dev.active_profile_id = active_profile_id.clone();
            (dev.name.clone(), dev.source)
        } else {
            (device_id.to_string(), InputSourceKind::WindowsGamepad)
        };

        let pref = InputDevicePreference {
            device_id: device_id.to_string(),
            name,
            source,
            active_profile_id,
            deadzone: clamped_dz,
            sensitivity: clamped_sens,
            updated_at_ms: now_ms(),
        };
        inner.store.save_input_device_preference(&pref)?;
        Ok(pref)
    }

    pub async fn list_controller_mappings(&self) -> Result<Vec<ControllerMappingConfig>, String> {
        self.inner.lock().await.store.list_controller_mappings()
    }

    pub async fn save_controller_mapping(
        &self,
        mut config: ControllerMappingConfig,
    ) -> Result<ControllerMappingConfig, String> {
        let validation = validate_controller_mapping(&config);
        if !validation.valid {
            return Err(validation.errors.join(" "));
        }
        config.deadzone = config.deadzone.clamp(0.0, 0.9);
        config.sensitivity = config.sensitivity.clamp(0.1, 4.0);
        config.trigger_threshold = config.trigger_threshold.clamp(0.01, 0.95);
        config.overlay_opacity = config.overlay_opacity.clamp(0.2, 1.0);
        if config.created_at_ms == 0 {
            config.created_at_ms = now_ms();
        }
        config.updated_at_ms = now_ms();
        self.inner
            .lock()
            .await
            .store
            .save_controller_mapping(&config)?;
        Ok(config)
    }

    pub async fn delete_controller_mapping(
        &self,
        id: &str,
    ) -> Result<Vec<ControllerMappingConfig>, String> {
        let inner = self.inner.lock().await;
        let list = inner.store.list_controller_mappings()?;
        if list.len() <= 1 {
            return Err("At least one controller profile must remain.".to_string());
        }
        inner.store.delete_controller_mapping(id)?;
        inner.store.list_controller_mappings()
    }

    pub async fn duplicate_controller_mapping(
        &self,
        id: &str,
        new_name: Option<String>,
    ) -> Result<ControllerMappingConfig, String> {
        let list = self.list_controller_mappings().await?;
        let src = list
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("Controller profile `{id}` not found."))?;
        let ts = now_ms();
        let copy = ControllerMappingConfig {
            id: format!("ctrl-{}", uuid::Uuid::new_v4()),
            name: new_name.unwrap_or_else(|| format!("{} (Copy)", src.name)),
            created_at_ms: ts,
            updated_at_ms: ts,
            ..src
        };
        self.save_controller_mapping(copy).await
    }

    pub async fn rename_controller_mapping(
        &self,
        id: &str,
        new_name: String,
    ) -> Result<ControllerMappingConfig, String> {
        let trimmed = new_name.trim().to_string();
        if trimmed.is_empty() {
            return Err("Profile name cannot be empty.".to_string());
        }
        let list = self.list_controller_mappings().await?;
        let mut src = list
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("Controller profile `{id}` not found."))?;
        src.name = trimmed;
        self.save_controller_mapping(src).await
    }

    pub async fn export_controller_mapping(&self, id: &str) -> Result<String, String> {
        let list = self.list_controller_mappings().await?;
        let src = list
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("Controller profile `{id}` not found."))?;
        serde_json::to_string_pretty(&src).map_err(|e| format!("Failed exporting profile: {e}"))
    }

    pub async fn import_controller_mapping(
        &self,
        raw_json: &str,
    ) -> Result<ControllerMappingConfig, String> {
        let mut parsed: ControllerMappingConfig = serde_json::from_str(raw_json)
            .map_err(|e| format!("Invalid controller profile JSON: {e}"))?;
        let validation = validate_controller_mapping(&parsed);
        if !validation.valid {
            return Err(validation.errors.join(" "));
        }
        parsed.id = format!("ctrl-{}", uuid::Uuid::new_v4());
        parsed.created_at_ms = now_ms();
        self.save_controller_mapping(parsed).await
    }

    /// Validates, deduplicates, and normalizes an incoming event from any input source.
    pub async fn process_event(&self, event: UnifiedInputEvent) -> NormalizedDispatchResult {
        let mut inner = self.inner.lock().await;

        if let Some(ref eid) = event.event_id {
            if !eid.trim().is_empty() {
                if inner.seen_event_ids.contains(eid) {
                    inner.deduplicated_events += 1;
                    return NormalizedDispatchResult {
                        accepted: false,
                        deduplicated: true,
                        device_id: event.device_id,
                        source: event.source,
                        normalized_value: None,
                        pressed: None,
                        reason: Some("duplicate_event_id".to_string()),
                    };
                }
                if inner.seen_event_order.len() >= MAX_SEEN_EVENT_IDS {
                    if let Some(old) = inner.seen_event_order.pop_front() {
                        inner.seen_event_ids.remove(&old);
                    }
                }
                inner.seen_event_ids.insert(eid.clone());
                inner.seen_event_order.push_back(eid.clone());
            }
        }

        let Some(dev) = inner.devices.get_mut(&event.device_id) else {
            inner.rejected_events += 1;
            return NormalizedDispatchResult {
                accepted: false,
                deduplicated: false,
                device_id: event.device_id,
                source: event.source,
                normalized_value: None,
                pressed: None,
                reason: Some("unregistered_device".to_string()),
            };
        };

        if dev.state != InputDeviceConnectionState::Connected {
            inner.rejected_events += 1;
            return NormalizedDispatchResult {
                accepted: false,
                deduplicated: false,
                device_id: event.device_id,
                source: event.source,
                normalized_value: None,
                pressed: None,
                reason: Some("device_disconnected".to_string()),
            };
        }

        dev.last_seen_ms = now_ms();
        let deadzone = dev.deadzone;
        let sensitivity = dev.sensitivity;
        let caps = dev.capabilities.clone();
        let state = inner
            .runtime_states
            .entry(event.device_id.clone())
            .or_default();

        match event.payload {
            UnifiedEventPayload::Button { control, pressed } => {
                if !caps.buttons {
                    inner.rejected_events += 1;
                    return NormalizedDispatchResult {
                        accepted: false,
                        deduplicated: false,
                        device_id: event.device_id,
                        source: event.source,
                        normalized_value: None,
                        pressed: None,
                        reason: Some("capability_unsupported".to_string()),
                    };
                }
                if state.pressed_buttons.get(&control).copied() == Some(pressed) {
                    inner.deduplicated_events += 1;
                    return NormalizedDispatchResult {
                        accepted: false,
                        deduplicated: true,
                        device_id: event.device_id,
                        source: event.source,
                        normalized_value: None,
                        pressed: Some(pressed),
                        reason: Some("duplicate_button_state".to_string()),
                    };
                }
                state.pressed_buttons.insert(control, pressed);
                inner.total_events_processed += 1;
                NormalizedDispatchResult {
                    accepted: true,
                    deduplicated: false,
                    device_id: event.device_id,
                    source: event.source,
                    normalized_value: None,
                    pressed: Some(pressed),
                    reason: None,
                }
            }
            UnifiedEventPayload::Axis { control, value } => {
                if !caps.axes {
                    inner.rejected_events += 1;
                    return NormalizedDispatchResult {
                        accepted: false,
                        deduplicated: false,
                        device_id: event.device_id,
                        source: event.source,
                        normalized_value: None,
                        pressed: None,
                        reason: Some("capability_unsupported".to_string()),
                    };
                }
                let norm = normalize_axis(value, deadzone, sensitivity);
                state.axis_values.insert(control, norm);
                inner.total_events_processed += 1;
                NormalizedDispatchResult {
                    accepted: true,
                    deduplicated: false,
                    device_id: event.device_id,
                    source: event.source,
                    normalized_value: Some(norm),
                    pressed: None,
                    reason: None,
                }
            }
            UnifiedEventPayload::Trigger { control, value } => {
                if !caps.triggers {
                    inner.rejected_events += 1;
                    return NormalizedDispatchResult {
                        accepted: false,
                        deduplicated: false,
                        device_id: event.device_id,
                        source: event.source,
                        normalized_value: None,
                        pressed: None,
                        reason: Some("capability_unsupported".to_string()),
                    };
                }
                let norm = normalize_trigger(value, DEFAULT_TRIGGER_DEADZONE);
                state.trigger_values.insert(control, norm);
                inner.total_events_processed += 1;
                NormalizedDispatchResult {
                    accepted: true,
                    deduplicated: false,
                    device_id: event.device_id,
                    source: event.source,
                    normalized_value: Some(norm),
                    pressed: None,
                    reason: None,
                }
            }
            UnifiedEventPayload::Dpad { .. } | UnifiedEventPayload::Touch { .. } => {
                inner.total_events_processed += 1;
                NormalizedDispatchResult {
                    accepted: true,
                    deduplicated: false,
                    device_id: event.device_id,
                    source: event.source,
                    normalized_value: None,
                    pressed: None,
                    reason: None,
                }
            }
            UnifiedEventPayload::DeviceState { state: next_state } => {
                if let Some(d) = inner.devices.get_mut(&event.device_id) {
                    d.state = next_state;
                }
                inner.total_events_processed += 1;
                NormalizedDispatchResult {
                    accepted: true,
                    deduplicated: false,
                    device_id: event.device_id,
                    source: event.source,
                    normalized_value: None,
                    pressed: None,
                    reason: None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gamepad_info(id: &str, source: InputSourceKind) -> InputDeviceInfo {
        InputDeviceInfo {
            device_id: id.to_string(),
            name: format!("Controller {id}"),
            source,
            transport: InputTransportKind::Usb,
            state: InputDeviceConnectionState::Connected,
            capabilities: InputDeviceCapabilities {
                buttons: true,
                axes: true,
                triggers: true,
                dpad: true,
                touch: false,
                max_pointers: 0,
            },
            active_profile_id: None,
            deadzone: 0.15,
            sensitivity: 1.0,
            last_seen_ms: 0,
        }
    }

    #[test]
    fn normalizes_axes_triggers_and_deadzones() {
        assert_eq!(normalize_axis(0.10, 0.15, 1.0), 0.0);
        assert_eq!(normalize_axis(-0.14, 0.15, 1.0), 0.0);
        let full = normalize_axis(1.0, 0.15, 1.0);
        assert!((full - 1.0).abs() < 1e-6);
        let neg = normalize_axis(-1.0, 0.15, 1.0);
        assert!((neg + 1.0).abs() < 1e-6);

        assert_eq!(normalize_trigger(0.03, 0.05), 0.0);
        assert!((normalize_trigger(1.0, 0.05) - 1.0).abs() < 1e-6);
    }

    #[tokio::test]
    async fn manages_registration_dedup_disconnect_reconnect_and_multi_source() {
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let mgr = UnifiedInputManager::with_store(store);

        // Register two simultaneous sources: Windows gamepad + Phone controller
        mgr.register_device(gamepad_info("win-pad-1", InputSourceKind::WindowsGamepad))
            .await
            .unwrap();
        mgr.register_device(gamepad_info("phone-ctrl-1", InputSourceKind::PhoneController))
            .await
            .unwrap();
        assert_eq!(mgr.list_devices().await.len(), 2);

        // Duplicate button press is deduplicated; release is accepted
        let press1 = mgr
            .process_event(UnifiedInputEvent {
                event_id: Some("e1".to_string()),
                device_id: "win-pad-1".to_string(),
                source: InputSourceKind::WindowsGamepad,
                timestamp_ms: 100,
                payload: UnifiedEventPayload::Button {
                    control: "ButtonSouth".to_string(),
                    pressed: true,
                },
            })
            .await;
        assert!(press1.accepted);

        let dup_state = mgr
            .process_event(UnifiedInputEvent {
                event_id: Some("e2".to_string()),
                device_id: "win-pad-1".to_string(),
                source: InputSourceKind::WindowsGamepad,
                timestamp_ms: 101,
                payload: UnifiedEventPayload::Button {
                    control: "ButtonSouth".to_string(),
                    pressed: true,
                },
            })
            .await;
        assert!(!dup_state.accepted);
        assert!(dup_state.deduplicated);

        // Disconnect blocks events cleanly, reconnect restores
        mgr.disconnect_device("win-pad-1").await.unwrap();
        let after_dc = mgr
            .process_event(UnifiedInputEvent {
                event_id: Some("e3".to_string()),
                device_id: "win-pad-1".to_string(),
                source: InputSourceKind::WindowsGamepad,
                timestamp_ms: 102,
                payload: UnifiedEventPayload::Button {
                    control: "ButtonSouth".to_string(),
                    pressed: false,
                },
            })
            .await;
        assert!(!after_dc.accepted);
        assert_eq!(after_dc.reason.as_deref(), Some("device_disconnected"));

        // Reconnect and verify preference persistence
        mgr.update_device_preferences("win-pad-1", 0.25, 1.5, Some("xbox-preset".to_string()))
            .await
            .unwrap();
        let reconnected = mgr
            .register_device(gamepad_info("win-pad-1", InputSourceKind::WindowsGamepad))
            .await
            .unwrap();
        assert_eq!(reconnected.state, InputDeviceConnectionState::Connected);
        assert!((reconnected.deadzone - 0.25).abs() < 1e-6);
        assert!((reconnected.sensitivity - 1.5).abs() < 1e-6);
        assert_eq!(reconnected.active_profile_id.as_deref(), Some("xbox-preset"));
    }

    #[tokio::test]
    async fn validates_duplicates_renames_exports_imports_and_deletes_profiles() {
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let mgr = UnifiedInputManager::with_store(store);

        let initial = mgr.list_controller_mappings().await.unwrap();
        assert_eq!(initial.len(), 5);

        // Duplicate & rename
        let dup = mgr
            .duplicate_controller_mapping(&initial[0].id, Some("My FPS".to_string()))
            .await
            .unwrap();
        assert_eq!(dup.name, "My FPS");

        let renamed = mgr
            .rename_controller_mapping(&dup.id, "My FPS Renamed".to_string())
            .await
            .unwrap();
        assert_eq!(renamed.name, "My FPS Renamed");

        // Export & import
        let exported = mgr.export_controller_mapping(&renamed.id).await.unwrap();
        let imported = mgr.import_controller_mapping(&exported).await.unwrap();
        assert_ne!(imported.id, renamed.id);

        // Reject malformed import
        assert!(mgr.import_controller_mapping("{bad json").await.is_err());

        // Validation catches duplicate control conflicts & invalid bounds
        let bad_cfg = ControllerMappingConfig {
            id: "c1".to_string(),
            name: "Conflict".to_string(),
            deadzone: 0.12,
            sensitivity: 1.0,
            mappings: vec![
                ControllerControlMapping {
                    control: "ButtonSouth".to_string(),
                    target_kind: ControllerMappingTargetKind::TouchTap,
                    android_keycode: None,
                    norm_x: Some(0.5),
                    norm_y: Some(0.5),
                    radius: None,
                    enabled: true,
                },
                ControllerControlMapping {
                    control: "ButtonSouth".to_string(),
                    target_kind: ControllerMappingTargetKind::AndroidKey,
                    android_keycode: Some(96),
                    norm_x: None,
                    norm_y: None,
                    radius: None,
                    enabled: true,
                },
            ],
            ..Default::default()
        };
        let val = validate_controller_mapping(&bad_cfg);
        assert!(val.valid);
        assert_eq!(val.conflicts.len(), 1);

        // Delete imported profile
        let after_del = mgr.delete_controller_mapping(&imported.id).await.unwrap();
        assert!(!after_del.iter().any(|c| c.id == imported.id));
    }
}
