//! Windows physical controller discovery and polling via dynamic XInput
//! (`xinput1_4.dll` with `xinput9_1_0.dll` fallback).
//! Zero additional Cargo dependencies; runs isolated from video decoding.

use crate::input::unified_manager::{
    InputDeviceCapabilities, InputDeviceConnectionState, InputDeviceInfo, InputSourceKind,
    InputTransportKind, UnifiedEventPayload, UnifiedInputEvent, DEFAULT_AXIS_DEADZONE,
    DEFAULT_SENSITIVITY,
};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub const XINPUT_MAX_SLOTS: u32 = 4;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XInputGamepad {
    pub w_buttons: u16,
    pub b_left_trigger: u8,
    pub b_right_trigger: u8,
    pub s_thumb_lx: i16,
    pub s_thumb_ly: i16,
    pub s_thumb_rx: i16,
    pub s_thumb_ry: i16,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XInputState {
    pub dw_packet_number: u32,
    pub gamepad: XInputGamepad,
}

pub const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
pub const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
pub const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
pub const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
pub const XINPUT_GAMEPAD_START: u16 = 0x0010;
pub const XINPUT_GAMEPAD_BACK: u16 = 0x0020;
pub const XINPUT_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
pub const XINPUT_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
pub const XINPUT_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
pub const XINPUT_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
pub const XINPUT_GAMEPAD_A: u16 = 0x1000;
pub const XINPUT_GAMEPAD_B: u16 = 0x2000;
pub const XINPUT_GAMEPAD_X: u16 = 0x4000;
pub const XINPUT_GAMEPAD_Y: u16 = 0x8000;

const XINPUT_BUTTON_MAP: &[(u16, &str)] = &[
    (XINPUT_GAMEPAD_A, "ButtonSouth"),
    (XINPUT_GAMEPAD_B, "ButtonEast"),
    (XINPUT_GAMEPAD_X, "ButtonWest"),
    (XINPUT_GAMEPAD_Y, "ButtonNorth"),
    (XINPUT_GAMEPAD_LEFT_SHOULDER, "LeftShoulder"),
    (XINPUT_GAMEPAD_RIGHT_SHOULDER, "RightShoulder"),
    (XINPUT_GAMEPAD_START, "Start"),
    (XINPUT_GAMEPAD_BACK, "Select"),
    (XINPUT_GAMEPAD_LEFT_THUMB, "LeftStick"),
    (XINPUT_GAMEPAD_RIGHT_THUMB, "RightStick"),
    (XINPUT_GAMEPAD_DPAD_UP, "DpadUp"),
    (XINPUT_GAMEPAD_DPAD_DOWN, "DpadDown"),
    (XINPUT_GAMEPAD_DPAD_LEFT, "DpadLeft"),
    (XINPUT_GAMEPAD_DPAD_RIGHT, "DpadRight"),
];

pub fn normalize_i16_axis(raw: i16) -> f64 {
    if raw >= 0 {
        (raw as f64) / 32767.0
    } else {
        (raw as f64) / 32768.0
    }
}

pub fn xinput_device_info(slot: u32) -> InputDeviceInfo {
    InputDeviceInfo {
        device_id: format!("win-xinput-{slot}"),
        name: format!("Windows XInput Controller #{}", slot + 1),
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
        deadzone: DEFAULT_AXIS_DEADZONE,
        sensitivity: DEFAULT_SENSITIVITY,
        last_seen_ms: now_ms(),
    }
}

/// Computes `UnifiedInputEvent` diffs between `prev` and `curr` XInput states.
pub fn diff_xinput_states(
    slot: u32,
    prev: Option<&XInputGamepad>,
    curr: &XInputGamepad,
) -> Vec<UnifiedInputEvent> {
    let device_id = format!("win-xinput-{slot}");
    let ts = now_ms();
    let prev_gp = prev.copied().unwrap_or_default();
    let mut events = Vec::new();

    for &(mask, control) in XINPUT_BUTTON_MAP {
        let was_pressed = (prev_gp.w_buttons & mask) != 0;
        let is_pressed = (curr.w_buttons & mask) != 0;
        if was_pressed != is_pressed || prev.is_none() && is_pressed {
            events.push(UnifiedInputEvent {
                event_id: None,
                device_id: device_id.clone(),
                source: InputSourceKind::WindowsGamepad,
                timestamp_ms: ts,
                payload: UnifiedEventPayload::Button {
                    control: control.to_string(),
                    pressed: is_pressed,
                },
            });
        }
    }

    let push_axis = |events: &mut Vec<UnifiedInputEvent>, control: &str, p: i16, c: i16| {
        if prev.is_none() || (c as i32 - p as i32).abs() > 128 {
            events.push(UnifiedInputEvent {
                event_id: None,
                device_id: device_id.clone(),
                source: InputSourceKind::WindowsGamepad,
                timestamp_ms: ts,
                payload: UnifiedEventPayload::Axis {
                    control: control.to_string(),
                    value: normalize_i16_axis(c),
                },
            });
        }
    };
    push_axis(&mut events, "LeftStickX", prev_gp.s_thumb_lx, curr.s_thumb_lx);
    push_axis(&mut events, "LeftStickY", prev_gp.s_thumb_ly, curr.s_thumb_ly);
    push_axis(&mut events, "RightStickX", prev_gp.s_thumb_rx, curr.s_thumb_rx);
    push_axis(&mut events, "RightStickY", prev_gp.s_thumb_ry, curr.s_thumb_ry);

    if prev.is_none() || (curr.b_left_trigger as i16 - prev_gp.b_left_trigger as i16).abs() > 1 {
        events.push(UnifiedInputEvent {
            event_id: None,
            device_id: device_id.clone(),
            source: InputSourceKind::WindowsGamepad,
            timestamp_ms: ts,
            payload: UnifiedEventPayload::Trigger {
                control: "LeftTrigger".to_string(),
                value: (curr.b_left_trigger as f64) / 255.0,
            },
        });
    }
    if prev.is_none() || (curr.b_right_trigger as i16 - prev_gp.b_right_trigger as i16).abs() > 1 {
        events.push(UnifiedInputEvent {
            event_id: None,
            device_id,
            source: InputSourceKind::WindowsGamepad,
            timestamp_ms: ts,
            payload: UnifiedEventPayload::Trigger {
                control: "RightTrigger".to_string(),
                value: (curr.b_right_trigger as f64) / 255.0,
            },
        });
    }

    events
}

#[cfg(windows)]
type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

#[cfg(windows)]
pub struct DynamicXInput {
    _module: isize,
    get_state: XInputGetStateFn,
}

#[cfg(windows)]
impl DynamicXInput {
    pub fn load() -> Option<Self> {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        for dll in ["xinput1_4.dll\0", "xinput9_1_0.dll\0"] {
            let wide: Vec<u16> = dll.encode_utf16().collect();
            let module = unsafe { LoadLibraryW(wide.as_ptr()) };
            if !module.is_null() {
                let proc = unsafe { GetProcAddress(module, b"XInputGetState\0".as_ptr()) };
                if let Some(p) = proc {
                    let get_state: XInputGetStateFn = unsafe { std::mem::transmute(p) };
                    return Some(Self {
                        _module: module as isize,
                        get_state,
                    });
                }
            }
        }
        None
    }

    pub fn poll_slot(&self, slot: u32) -> Option<XInputState> {
        let mut st = XInputState::default();
        let res = unsafe { (self.get_state)(slot, &mut st) };
        if res == 0 {
            Some(st)
        } else {
            None
        }
    }
}

#[derive(Default)]
pub struct XInputPollerState {
    pub connected_slots: HashMap<u32, (u32, XInputGamepad)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffs_xinput_buttons_axes_and_triggers_accurately() {
        let g1 = XInputGamepad {
            w_buttons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_UP,
            b_left_trigger: 255,
            b_right_trigger: 0,
            s_thumb_lx: 32767,
            s_thumb_ly: -32768,
            s_thumb_rx: 0,
            s_thumb_ry: 0,
        };
        let events = diff_xinput_states(0, None, &g1);
        assert!(events.iter().any(|e| matches!(
            &e.payload,
            UnifiedEventPayload::Button { control, pressed: true } if control == "ButtonSouth"
        )));
        assert!(events.iter().any(|e| matches!(
            &e.payload,
            UnifiedEventPayload::Button { control, pressed: true } if control == "DpadUp"
        )));
        assert!(events.iter().any(|e| matches!(
            &e.payload,
            UnifiedEventPayload::Trigger { control, value } if control == "LeftTrigger" && (*value - 1.0).abs() < 1e-6
        )));

        // Releasing A produces ButtonSouth pressed=false
        let mut g2 = g1;
        g2.w_buttons &= !XINPUT_GAMEPAD_A;
        let events2 = diff_xinput_states(0, Some(&g1), &g2);
        assert!(events2.iter().any(|e| matches!(
            &e.payload,
            UnifiedEventPayload::Button { control, pressed: false } if control == "ButtonSouth"
        )));
    }
}
