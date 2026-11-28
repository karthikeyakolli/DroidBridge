//! Translates normalized `UnifiedInputEvent`s from any source (Windows
//! gamepad, Android HID gamepad, DroidBridge Phone Controller) into Android
//! control events via the existing `ScrcpyControlClient` & `TouchEventTranslator`,
//! and maintains throttled live snapshots for the Desktop Controller Tester.

use crate::input::scrcpy_control::{
    ControlSink, KeyDeliveryPacket, TouchDeliveryPacket, KEY_ACTION_DOWN, KEY_ACTION_UP,
    MOTION_ACTION_DOWN, MOTION_ACTION_MOVE, MOTION_ACTION_UP,
};
use crate::input::touch_translator::{DisplayGeometry, TouchEventTranslator};
use crate::input::unified_manager::{
    ControllerMappingConfig, ControllerMappingTargetKind, InputSourceKind, UnifiedEventPayload,
    UnifiedInputEvent, UnifiedInputManager,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

const CONTROLLER_POINTER_BASE_ID: i64 = 1100;
const MAX_CONTROLLER_POINTERS: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerLiveState {
    pub device_id: String,
    pub pressed_buttons: Vec<String>,
    pub axes: HashMap<String, f64>,
    pub raw_axes: HashMap<String, f64>,
    pub triggers: HashMap<String, f64>,
    pub raw_triggers: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputSourceToggleState {
    pub windows_gamepad: bool,
    pub android_gamepad: bool,
    pub phone_controller: bool,
    pub desktop_keyboard_mouse: bool,
}

impl Default for InputSourceToggleState {
    fn default() -> Self {
        Self {
            windows_gamepad: true,
            android_gamepad: true,
            phone_controller: true,
            desktop_keyboard_mouse: true,
        }
    }
}

pub fn default_android_keycode_for_control(control: &str) -> Option<i32> {
    match control {
        "ButtonSouth" => Some(96),   // KEYCODE_BUTTON_A
        "ButtonEast" => Some(97),    // KEYCODE_BUTTON_B
        "ButtonWest" => Some(99),    // KEYCODE_BUTTON_X
        "ButtonNorth" => Some(100),  // KEYCODE_BUTTON_Y
        "LeftShoulder" => Some(102), // KEYCODE_BUTTON_L1
        "RightShoulder" => Some(103),// KEYCODE_BUTTON_R1
        "LeftTriggerBtn" => Some(104),
        "RightTriggerBtn" => Some(105),
        "LeftStick" => Some(106),    // KEYCODE_BUTTON_THUMBL
        "RightStick" => Some(107),   // KEYCODE_BUTTON_THUMBR
        "Start" => Some(108),        // KEYCODE_BUTTON_START
        "Select" => Some(109),       // KEYCODE_BUTTON_SELECT
        "DpadUp" => Some(19),        // KEYCODE_DPAD_UP
        "DpadDown" => Some(20),      // KEYCODE_DPAD_DOWN
        "DpadLeft" => Some(21),      // KEYCODE_DPAD_LEFT
        "DpadRight" => Some(22),     // KEYCODE_DPAD_RIGHT
        _ => None,
    }
}

struct DeliveryInner {
    toggles: InputSourceToggleState,
    live_states: HashMap<String, ControllerLiveState>,
    active_keys: HashMap<(String, String), i32>,
    active_pointers: HashMap<(String, String), usize>,
    used_slots: [bool; MAX_CONTROLLER_POINTERS],
    translator: TouchEventTranslator,
}

impl Default for DeliveryInner {
    fn default() -> Self {
        Self {
            toggles: InputSourceToggleState::default(),
            live_states: HashMap::new(),
            active_keys: HashMap::new(),
            active_pointers: HashMap::new(),
            used_slots: [false; MAX_CONTROLLER_POINTERS],
            translator: TouchEventTranslator::new(
                DisplayGeometry::new(1080, 2400, "portrait").expect("default geom"),
            ),
        }
    }
}

pub struct ControllerDeliveryEngine {
    inner: Mutex<DeliveryInner>,
}

impl Default for ControllerDeliveryEngine {
    fn default() -> Self {
        Self {
            inner: Mutex::new(DeliveryInner::default()),
        }
    }
}

impl ControllerDeliveryEngine {
    pub async fn set_display_geometry(
        &self,
        width: u32,
        height: u32,
        orientation: &str,
    ) -> Result<(), String> {
        let mut guard = self.inner.lock().await;
        guard.translator.set_dimensions(width, height, orientation)
    }

    pub async fn get_source_toggles(&self) -> InputSourceToggleState {
        self.inner.lock().await.toggles.clone()
    }

    pub async fn set_source_toggles(&self, toggles: InputSourceToggleState) -> InputSourceToggleState {
        let mut guard = self.inner.lock().await;
        guard.toggles = toggles.clone();
        toggles
    }

    pub async fn set_source_toggles_and_cleanup<S: ControlSink>(
        &self,
        unified: &UnifiedInputManager,
        sink: &S,
        toggles: InputSourceToggleState,
    ) -> InputSourceToggleState {
        let prev = {
            let mut guard = self.inner.lock().await;
            let old = guard.toggles.clone();
            guard.toggles = toggles.clone();
            old
        };
        let disabled_sources = [
            (prev.windows_gamepad && !toggles.windows_gamepad, InputSourceKind::WindowsGamepad),
            (prev.android_gamepad && !toggles.android_gamepad, InputSourceKind::AndroidGamepad),
            (prev.phone_controller && !toggles.phone_controller, InputSourceKind::PhoneController),
        ];
        if disabled_sources.iter().any(|(d, _)| *d) {
            let devices = unified.list_devices().await;
            for dev in devices {
                if disabled_sources.iter().any(|(d, src)| *d && *src == dev.source) {
                    unified.reset_device_runtime_state(&dev.device_id).await;
                    self.cleanup_device(sink, &dev.device_id).await;
                }
            }
        }
        toggles
    }

    pub async fn get_live_states(&self) -> Vec<ControllerLiveState> {
        let guard = self.inner.lock().await;
        let mut list: Vec<ControllerLiveState> = guard.live_states.values().cloned().collect();
        list.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        list
    }

    fn is_source_enabled(toggles: &InputSourceToggleState, source: InputSourceKind) -> bool {
        match source {
            InputSourceKind::WindowsGamepad => toggles.windows_gamepad,
            InputSourceKind::AndroidGamepad => toggles.android_gamepad,
            InputSourceKind::PhoneController => toggles.phone_controller,
            InputSourceKind::WindowsKeyboard
            | InputSourceKind::WindowsMouse
            | InputSourceKind::VirtualOverlay => toggles.desktop_keyboard_mouse,
        }
    }

    /// Processes an event through `UnifiedInputManager` and delivers any mapped
    /// Android control packet to `sink` without blocking video.
    pub async fn ingest_and_deliver<S: ControlSink>(
        &self,
        unified: &UnifiedInputManager,
        sink: &S,
        event: UnifiedInputEvent,
        active_mapping: Option<&ControllerMappingConfig>,
    ) -> bool {
        {
            let guard = self.inner.lock().await;
            if !Self::is_source_enabled(&guard.toggles, event.source) {
                return false;
            }
        }

        let device_id = event.device_id.clone();
        let payload_clone = event.payload.clone();
        let (raw_axis_val, raw_trig_val) = match &payload_clone {
            UnifiedEventPayload::Axis { control, value } => {
                let mut v = *value;
                if let Some(cfg) = active_mapping {
                    if (control == "LeftStickY" && cfg.invert_left_y)
                        || (control == "RightStickY" && cfg.invert_right_y)
                    {
                        v = -v;
                    }
                }
                (Some((control.clone(), v)), None)
            }
            UnifiedEventPayload::Trigger { control, value } => (None, Some((control.clone(), *value))),
            _ => (None, None),
        };
        let mut adjusted_event = event;
        if let Some((ref c, v)) = raw_axis_val {
            adjusted_event.payload = UnifiedEventPayload::Axis {
                control: c.clone(),
                value: v,
            };
        }
        let res = unified.process_event(adjusted_event).await;
        if !res.accepted {
            return false;
        }

        // Update throttled live tester snapshot
        {
            let mut guard = self.inner.lock().await;
            let live = guard
                .live_states
                .entry(device_id.clone())
                .or_insert_with(|| ControllerLiveState {
                    device_id: device_id.clone(),
                    pressed_buttons: Vec::new(),
                    axes: HashMap::new(),
                    raw_axes: HashMap::new(),
                    triggers: HashMap::new(),
                    raw_triggers: HashMap::new(),
                });
            if let Some((c, rv)) = raw_axis_val {
                live.raw_axes.insert(c, rv);
            }
            if let Some((c, rv)) = raw_trig_val {
                live.raw_triggers.insert(c, rv);
            }
            match &payload_clone {
                UnifiedEventPayload::Button { control, pressed } => {
                    if *pressed {
                        if !live.pressed_buttons.contains(control) {
                            live.pressed_buttons.push(control.clone());
                        }
                    } else {
                        live.pressed_buttons.retain(|b| b != control);
                    }
                }
                UnifiedEventPayload::Axis { control, .. } => {
                    if let Some(v) = res.normalized_value {
                        live.axes.insert(control.clone(), v);
                    }
                }
                UnifiedEventPayload::Trigger { control, .. } => {
                    if let Some(v) = res.normalized_value {
                        live.triggers.insert(control.clone(), v);
                    }
                }
                _ => {}
            }
        }

        // Deliver mapped action to Android (send_* safely no-ops if control channel is not open)
        match payload_clone {
            UnifiedEventPayload::Button { control, pressed } => {
                let mapped = active_mapping.and_then(|cfg| {
                    cfg.mappings
                        .iter()
                        .find(|m| m.enabled && m.control == control)
                });
                if let Some(m) = mapped {
                    match m.target_kind {
                        ControllerMappingTargetKind::AndroidKey => {
                            if let Some(kc) = m.android_keycode {
                                self.send_key_for_device(sink, &device_id, &control, kc, pressed)
                                    .await;
                            }
                        }
                        ControllerMappingTargetKind::TouchTap
                        | ControllerMappingTargetKind::TouchHold => {
                            if let (Some(nx), Some(ny)) = (m.norm_x, m.norm_y) {
                                self.send_touch_for_device(
                                    sink,
                                    &device_id,
                                    &control,
                                    nx,
                                    ny,
                                    pressed,
                                )
                                .await;
                            }
                        }
                        _ => {}
                    }
                } else if let Some(kc) = default_android_keycode_for_control(&control) {
                    self.send_key_for_device(sink, &device_id, &control, kc, pressed)
                        .await;
                }
            }
            UnifiedEventPayload::Axis { control, .. } => {
                if res.normalized_value.is_none() {
                    return true;
                }
                let stick_group = if control.starts_with("LeftStick") {
                    Some(("LeftStick", "LeftStickX", "LeftStickY"))
                } else if control.starts_with("RightStick") {
                    Some(("RightStick", "RightStickX", "RightStickY"))
                } else {
                    None
                };
                if let (Some(cfg), Some((group_key, x_ctrl, y_ctrl))) = (active_mapping, stick_group) {
                    if let Some(m) = cfg.mappings.iter().find(|m| {
                        m.enabled
                            && m.target_kind == ControllerMappingTargetKind::AnalogStick
                            && (m.control == control || m.control == group_key || m.control == x_ctrl)
                    }) {
                        if let (Some(cx), Some(cy)) = (m.norm_x, m.norm_y) {
                            let (lx, ly) = {
                                let guard = self.inner.lock().await;
                                let live = guard.live_states.get(&device_id);
                                (
                                    live.and_then(|s| s.axes.get(x_ctrl).copied()).unwrap_or(0.0),
                                    live.and_then(|s| s.axes.get(y_ctrl).copied()).unwrap_or(0.0),
                                )
                            };
                            let r = m.radius.unwrap_or(0.08);
                            let nx = (cx + lx * r).clamp(0.0, 1.0);
                            let ny = (cy - ly * r).clamp(0.0, 1.0);
                            let active = lx.abs() > 0.01 || ly.abs() > 0.01;
                            self.send_touch_for_device(sink, &device_id, group_key, nx, ny, active)
                                .await;
                        }
                    }
                }
            }
            UnifiedEventPayload::Trigger { control, .. } => {
                let Some(norm_v) = res.normalized_value else {
                    return true;
                };
                if let Some(cfg) = active_mapping {
                    if let Some(m) = cfg
                        .mappings
                        .iter()
                        .find(|m| m.enabled && m.control == control && m.target_kind == ControllerMappingTargetKind::TriggerTouch)
                    {
                        if let (Some(nx), Some(ny)) = (m.norm_x, m.norm_y) {
                            let thresh = cfg.trigger_threshold.clamp(0.01, 0.95);
                            self.send_touch_for_device(
                                sink,
                                &device_id,
                                &control,
                                nx,
                                ny,
                                norm_v > thresh,
                            )
                            .await;
                        }
                    }
                }
            }
            _ => {}
        }

        true
    }

    async fn send_key_for_device<S: ControlSink>(
        &self,
        sink: &S,
        device_id: &str,
        control: &str,
        keycode: i32,
        pressed: bool,
    ) {
        {
            let mut guard = self.inner.lock().await;
            let key = (device_id.to_string(), control.to_string());
            if pressed {
                guard.active_keys.insert(key, keycode);
            } else {
                guard.active_keys.remove(&key);
            }
        }
        let _ = sink
            .send_keycode(KeyDeliveryPacket {
                action: if pressed { KEY_ACTION_DOWN } else { KEY_ACTION_UP },
                keycode,
                repeat: 0,
                meta_state: 0,
            })
            .await;
    }

    async fn send_touch_for_device<S: ControlSink>(
        &self,
        sink: &S,
        device_id: &str,
        control: &str,
        norm_x: f64,
        norm_y: f64,
        pressed: bool,
    ) {
        let packet = {
            let mut guard = self.inner.lock().await;
            let Ok(point) = guard.translator.normalized_to_device(norm_x, norm_y) else {
                return;
            };
            let key = (device_id.to_string(), control.to_string());
            if pressed {
                if let Some(&slot) = guard.active_pointers.get(&key) {
                    Some(TouchDeliveryPacket {
                        action: MOTION_ACTION_MOVE,
                        pointer_id: CONTROLLER_POINTER_BASE_ID + slot as i64,
                        point,
                        pressure: u16::MAX,
                    })
                } else if let Some(slot) = guard.used_slots.iter().position(|u| !*u) {
                    guard.used_slots[slot] = true;
                    guard.active_pointers.insert(key, slot);
                    Some(TouchDeliveryPacket {
                        action: MOTION_ACTION_DOWN,
                        pointer_id: CONTROLLER_POINTER_BASE_ID + slot as i64,
                        point,
                        pressure: u16::MAX,
                    })
                } else {
                    None
                }
            } else if let Some(slot) = guard.active_pointers.remove(&key) {
                guard.used_slots[slot] = false;
                Some(TouchDeliveryPacket {
                    action: MOTION_ACTION_UP,
                    pointer_id: CONTROLLER_POINTER_BASE_ID + slot as i64,
                    point,
                    pressure: 0,
                })
            } else {
                None
            }
        };
        if let Some(pkt) = packet {
            let _ = sink.send_touch(pkt).await;
        }
    }

    /// Releases all active Android keys and touch pointers owned by `device_id`
    /// without disturbing other connected controllers.
    pub async fn cleanup_device<S: ControlSink>(&self, sink: &S, device_id: &str) {
        let (keys_to_release, ptrs_to_release, point_opt) = {
            let mut guard = self.inner.lock().await;
            guard.live_states.remove(device_id);
            let k_keys: Vec<(String, String)> = guard
                .active_keys
                .keys()
                .filter(|(d, _)| d == device_id)
                .cloned()
                .collect();
            let mut keys = Vec::new();
            for k in k_keys {
                if let Some(kc) = guard.active_keys.remove(&k) {
                    keys.push(kc);
                }
            }
            let p_keys: Vec<(String, String)> = guard
                .active_pointers
                .keys()
                .filter(|(d, _)| d == device_id)
                .cloned()
                .collect();
            let mut ptrs = Vec::new();
            for p in p_keys {
                if let Some(slot) = guard.active_pointers.remove(&p) {
                    guard.used_slots[slot] = false;
                    ptrs.push(CONTROLLER_POINTER_BASE_ID + slot as i64);
                }
            }
            let pt = guard.translator.normalized_to_device(0.5, 0.5).ok();
            (keys, ptrs, pt)
        };

        for kc in keys_to_release {
            let _ = sink
                .send_keycode(KeyDeliveryPacket {
                    action: KEY_ACTION_UP,
                    keycode: kc,
                    repeat: 0,
                    meta_state: 0,
                })
                .await;
        }
        if let Some(pt) = point_opt {
            for pid in ptrs_to_release {
                let _ = sink
                    .send_touch(TouchDeliveryPacket {
                        action: MOTION_ACTION_UP,
                        pointer_id: pid,
                        point: pt,
                        pressure: 0,
                    })
                    .await;
            }
        }
    }
}

/// Spawns the background Windows XInput + Android Companion controller polling
/// loop, completely isolated from `MirrorManager` and video decoding.
pub fn spawn_controller_runtime_loop(
    unified: Arc<UnifiedInputManager>,
    delivery: Arc<ControllerDeliveryEngine>,
    sink: Arc<crate::input::scrcpy_control::ScrcpyControlClient>,
    conn_state: crate::connection_manager::SharedConnectionState,
) {
    tokio::spawn(async move {
        #[cfg(windows)]
        let xinput = crate::input::windows_gamepad::DynamicXInput::load();
        #[cfg(windows)]
        let mut xinput_state = crate::input::windows_gamepad::XInputPollerState::default();
        let mut companion_tick: u8 = 0;

        loop {
            // 1. Poll Windows XInput slots 0..4 (~60 Hz when active)
            #[cfg(windows)]
            if let Some(ref xi) = xinput {
                for slot in 0..crate::input::windows_gamepad::XINPUT_MAX_SLOTS {
                    if let Some(st) = xi.poll_slot(slot) {
                        let prev = xinput_state.connected_slots.get(&slot).cloned();
                        if prev.is_none() {
                            let info = crate::input::windows_gamepad::xinput_device_info(slot);
                            let _ = unified.register_device(info).await;
                        }
                        let should_diff = prev
                            .as_ref()
                            .map(|(pkt, _)| *pkt != st.dw_packet_number)
                            .unwrap_or(true);
                        if should_diff {
                            let events = crate::input::windows_gamepad::diff_xinput_states(
                                slot,
                                prev.as_ref().map(|(_, gp)| gp),
                                &st.gamepad,
                            );
                            let mappings = unified.list_controller_mappings().await.unwrap_or_default();
                            let dev_id = format!("win-xinput-{slot}");
                            let active_map = mappings
                                .iter()
                                .find(|m| m.device_id.as_deref() == Some(dev_id.as_str()));
                            for ev in events {
                                delivery
                                    .ingest_and_deliver(&unified, sink.as_ref(), ev, active_map)
                                    .await;
                            }
                            xinput_state
                                .connected_slots
                                .insert(slot, (st.dw_packet_number, st.gamepad));
                        }
                    } else if xinput_state.connected_slots.remove(&slot).is_some() {
                        let dev_id = format!("win-xinput-{slot}");
                        let _ = unified.disconnect_device(&dev_id).await;
                        delivery.cleanup_device(sink.as_ref(), &dev_id).await;
                    }
                }
            }

            // 2. Poll Android Companion (Android Physical HID + Phone Controller) every ~32 ms
            companion_tick = companion_tick.wrapping_add(1);
            if companion_tick % 2 == 0 {
                if let Ok(batch) = conn_state.poll_controller_events(64).await {
                    for dev_val in batch.devices {
                        if let Ok(info) =
                            serde_json::from_value::<crate::input::unified_manager::InputDeviceInfo>(
                                dev_val,
                            )
                        {
                            let _ = unified.register_device(info).await;
                        }
                    }
                    if !batch.events.is_empty() {
                        let mappings = unified.list_controller_mappings().await.unwrap_or_default();
                        for ev_val in batch.events {
                            if let Ok(ev) = serde_json::from_value::<UnifiedInputEvent>(ev_val) {
                                let active_map = mappings
                                    .iter()
                                    .find(|m| m.device_id.as_deref() == Some(ev.device_id.as_str()));
                                delivery
                                    .ingest_and_deliver(&unified, sink.as_ref(), ev, active_map)
                                    .await;
                            }
                        }
                    }
                }
            }

            tokio::time::sleep(std::time::Duration::from_millis(16)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::config_store::InputConfigStore;
    use crate::input::unified_manager::{
        ControllerControlMapping, InputDeviceCapabilities, InputDeviceConnectionState,
        InputDeviceInfo, InputTransportKind,
    };
    use std::future::Future;
    use std::pin::Pin;
    use tokio::sync::Mutex as TokioMutex;

    #[derive(Default)]
    struct MockSink {
        keys: TokioMutex<Vec<KeyDeliveryPacket>>,
        touches: TokioMutex<Vec<TouchDeliveryPacket>>,
    }

    impl ControlSink for MockSink {
        fn send_touch<'a>(
            &'a self,
            packet: TouchDeliveryPacket,
        ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
            Box::pin(async move {
                self.touches.lock().await.push(packet);
                Ok(())
            })
        }

        fn send_keycode<'a>(
            &'a self,
            packet: KeyDeliveryPacket,
        ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
            Box::pin(async move {
                self.keys.lock().await.push(packet);
                Ok(())
            })
        }
    }

    #[tokio::test]
    async fn delivers_mapped_touch_and_isolates_multi_device_cleanup() {
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let unified = UnifiedInputManager::with_store(store);
        let delivery = ControllerDeliveryEngine::default();
        let sink = MockSink::default();

        for (id, src) in [
            ("win-xinput-0", InputSourceKind::WindowsGamepad),
            ("phone-ctrl-1", InputSourceKind::PhoneController),
        ] {
            unified
                .register_device(InputDeviceInfo {
                    device_id: id.to_string(),
                    name: id.to_string(),
                    source: src,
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
                    deadzone: 0.12,
                    sensitivity: 1.0,
                    last_seen_ms: 0,
                })
                .await
                .unwrap();
        }

        let mapping = ControllerMappingConfig {
            id: "m1".to_string(),
            name: "FPS".to_string(),
            preset_kind: "fps".to_string(),
            category: "fps".to_string(),
            device_id: Some("win-xinput-0".to_string()),
            deadzone: 0.12,
            sensitivity: 1.0,
            mappings: vec![ControllerControlMapping {
                control: "ButtonSouth".to_string(),
                target_kind: ControllerMappingTargetKind::TouchTap,
                android_keycode: None,
                norm_x: Some(0.8),
                norm_y: Some(0.8),
                radius: None,
                enabled: true,
            }],
            ..Default::default()
        };

        // Press ButtonSouth on win-xinput-0 -> touch down; press ButtonEast on phone-ctrl-1 -> key down
        delivery
            .ingest_and_deliver(
                &unified,
                &sink,
                UnifiedInputEvent {
                    event_id: None,
                    device_id: "win-xinput-0".to_string(),
                    source: InputSourceKind::WindowsGamepad,
                    timestamp_ms: 1,
                    payload: UnifiedEventPayload::Button {
                        control: "ButtonSouth".to_string(),
                        pressed: true,
                    },
                },
                Some(&mapping),
            )
            .await;
        delivery
            .ingest_and_deliver(
                &unified,
                &sink,
                UnifiedInputEvent {
                    event_id: None,
                    device_id: "phone-ctrl-1".to_string(),
                    source: InputSourceKind::PhoneController,
                    timestamp_ms: 2,
                    payload: UnifiedEventPayload::Button {
                        control: "ButtonEast".to_string(),
                        pressed: true,
                    },
                },
                None,
            )
            .await;

        assert_eq!(sink.touches.lock().await.len(), 1);
        assert_eq!(sink.keys.lock().await.len(), 1);

        // Cleanup win-xinput-0 releases ONLY win-xinput-0's touch, NOT phone-ctrl-1's key!
        unified.reset_device_runtime_state("win-xinput-0").await;
        delivery.cleanup_device(&sink, "win-xinput-0").await;
        assert_eq!(sink.touches.lock().await.len(), 2); // DOWN + UP
        assert_eq!(sink.keys.lock().await.len(), 1); // still only DOWN for phone-ctrl-1

        // Re-press ButtonSouth on win-xinput-0, then disable windows_gamepad source -> cleans up win-xinput-0 only
        delivery
            .ingest_and_deliver(
                &unified,
                &sink,
                UnifiedInputEvent {
                    event_id: None,
                    device_id: "win-xinput-0".to_string(),
                    source: InputSourceKind::WindowsGamepad,
                    timestamp_ms: 3,
                    payload: UnifiedEventPayload::Button {
                        control: "ButtonSouth".to_string(),
                        pressed: true,
                    },
                },
                Some(&mapping),
            )
            .await;
        assert_eq!(sink.touches.lock().await.len(), 3);

        delivery
            .set_source_toggles_and_cleanup(
                &unified,
                &sink,
                InputSourceToggleState {
                    windows_gamepad: false,
                    android_gamepad: true,
                    phone_controller: true,
                    desktop_keyboard_mouse: true,
                },
            )
            .await;
        assert_eq!(sink.touches.lock().await.len(), 4); // win-xinput-0 touch released
        assert_eq!(sink.keys.lock().await.len(), 1); // phone-ctrl-1 still untouched
    }

    #[tokio::test]
    async fn pairs_analog_stick_xy_into_single_touch_pointer() {
        let store = Arc::new(InputConfigStore::open_in_memory().unwrap());
        let unified = UnifiedInputManager::with_store(store);
        let delivery = ControllerDeliveryEngine::default();
        let sink = MockSink::default();

        unified
            .register_device(InputDeviceInfo {
                device_id: "win-xinput-0".to_string(),
                name: "Pad".to_string(),
                source: InputSourceKind::WindowsGamepad,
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
                deadzone: 0.1,
                sensitivity: 1.0,
                last_seen_ms: 0,
            })
            .await
            .unwrap();

        let stick_map = ControllerMappingConfig {
            id: "stick-map".to_string(),
            name: "Stick".to_string(),
            preset_kind: "fps".to_string(),
            category: "fps".to_string(),
            device_id: Some("win-xinput-0".to_string()),
            deadzone: 0.1,
            sensitivity: 1.0,
            mappings: vec![ControllerControlMapping {
                control: "LeftStick".to_string(),
                target_kind: ControllerMappingTargetKind::AnalogStick,
                android_keycode: None,
                norm_x: Some(0.25),
                norm_y: Some(0.75),
                radius: Some(0.10),
                enabled: true,
            }],
            ..Default::default()
        };

        delivery
            .ingest_and_deliver(
                &unified,
                &sink,
                UnifiedInputEvent {
                    event_id: None,
                    device_id: "win-xinput-0".to_string(),
                    source: InputSourceKind::WindowsGamepad,
                    timestamp_ms: 10,
                    payload: UnifiedEventPayload::Axis {
                        control: "LeftStickX".to_string(),
                        value: 1.0,
                    },
                },
                Some(&stick_map),
            )
            .await;
        delivery
            .ingest_and_deliver(
                &unified,
                &sink,
                UnifiedInputEvent {
                    event_id: None,
                    device_id: "win-xinput-0".to_string(),
                    source: InputSourceKind::WindowsGamepad,
                    timestamp_ms: 11,
                    payload: UnifiedEventPayload::Axis {
                        control: "LeftStickY".to_string(),
                        value: 1.0,
                    },
                },
                Some(&stick_map),
            )
            .await;

        let touches = sink.touches.lock().await;
        assert_eq!(touches.len(), 2);
        // Both X and Y updates share the SAME pointer_id!
        assert_eq!(touches[0].pointer_id, touches[1].pointer_id);
        assert_eq!(touches[0].action, MOTION_ACTION_DOWN);
        assert_eq!(touches[1].action, MOTION_ACTION_MOVE);
    }
}
