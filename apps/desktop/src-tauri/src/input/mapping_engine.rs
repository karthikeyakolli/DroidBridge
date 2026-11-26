use crate::input::models::{
    ControlActionType, ControlBinding, ControlProfile, InputTrigger, InputTriggerKind,
    RawInputEvent, MAX_SIMULTANEOUS_POINTERS,
};
use crate::input::scrcpy_control::{
    ControlSink, KeyDeliveryPacket, TouchDeliveryPacket, KEY_ACTION_DOWN, KEY_ACTION_UP,
    MOTION_ACTION_DOWN, MOTION_ACTION_MOVE, MOTION_ACTION_UP,
};
use crate::input::touch_translator::{DevicePoint, TouchEventTranslator};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
struct ActivePointer {
    pointer_id: i64,
    slot: usize,
    last_point: DevicePoint,
}

#[derive(Debug, Clone, Default)]
struct DirectionalState {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
}

impl DirectionalState {
    fn any_pressed(&self) -> bool {
        self.up || self.down || self.left || self.right
    }
}

pub struct InputMappingEngine {
    profile: Option<ControlProfile>,
    translator: TouchEventTranslator,
    pressed_triggers: HashSet<InputTrigger>,
    active_pointers: HashMap<String, ActivePointer>,
    used_slots: [bool; MAX_SIMULTANEOUS_POINTERS],
    directional_states: HashMap<String, DirectionalState>,
    active_android_keys: HashMap<String, i32>,
}

impl InputMappingEngine {
    pub fn new(translator: TouchEventTranslator) -> Self {
        Self {
            profile: None,
            translator,
            pressed_triggers: HashSet::new(),
            active_pointers: HashMap::new(),
            used_slots: [false; MAX_SIMULTANEOUS_POINTERS],
            directional_states: HashMap::new(),
            active_android_keys: HashMap::new(),
        }
    }

    pub fn translator(&self) -> &TouchEventTranslator {
        &self.translator
    }

    pub fn translator_mut(&mut self) -> &mut TouchEventTranslator {
        &mut self.translator
    }

    pub fn set_profile(&mut self, profile: Option<ControlProfile>) {
        self.profile = profile;
    }

    pub fn active_pointer_count(&self) -> usize {
        self.active_pointers.len()
    }

    pub fn active_trigger_codes(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .pressed_triggers
            .iter()
            .map(|t| t.code.clone())
            .collect();
        keys.sort();
        keys
    }

    pub fn handles_trigger(&self, trigger: &InputTrigger) -> bool {
        let Some(ref profile) = self.profile else {
            return false;
        };
        profile.bindings.iter().any(|b| {
            if !b.enabled {
                return false;
            }
            if b.action_type == ControlActionType::Directional {
                if trigger.kind != InputTriggerKind::Key {
                    return false;
                }
                if let Some(ref d) = b.direction_keys {
                    return trigger.code == d.up
                        || trigger.code == d.down
                        || trigger.code == d.left
                        || trigger.code == d.right;
                }
                false
            } else {
                &b.trigger == trigger
            }
        })
    }

    fn allocate_pointer(&mut self, binding_id: &str, point: DevicePoint) -> Option<ActivePointer> {
        if let Some(existing) = self.active_pointers.get(binding_id) {
            return Some(existing.clone());
        }
        let slot = self.used_slots.iter().position(|used| !*used)?;
        let pointer_id = TouchEventTranslator::pointer_id_for_slot(slot)?;
        self.used_slots[slot] = true;
        let ptr = ActivePointer {
            pointer_id,
            slot,
            last_point: point,
        };
        self.active_pointers.insert(binding_id.to_string(), ptr.clone());
        Some(ptr)
    }

    fn release_pointer(&mut self, binding_id: &str) -> Option<ActivePointer> {
        if let Some(ptr) = self.active_pointers.remove(binding_id) {
            if ptr.slot < MAX_SIMULTANEOUS_POINTERS {
                self.used_slots[ptr.slot] = false;
            }
            Some(ptr)
        } else {
            None
        }
    }

    pub async fn process_input<S: ControlSink>(
        &mut self,
        event: RawInputEvent,
        sink: &S,
    ) -> Result<bool, String> {
        if event.pressed {
            if self.pressed_triggers.contains(&event.trigger) {
                // Ignore OS key auto-repeat while key is already held
                return Ok(self.handles_trigger(&event.trigger));
            }
            if !self.handles_trigger(&event.trigger) {
                return Ok(false);
            }
            self.pressed_triggers.insert(event.trigger.clone());
        } else {
            let was_pressed = self.pressed_triggers.remove(&event.trigger);
            if !was_pressed && !self.handles_trigger(&event.trigger) {
                return Ok(false);
            }
        }

        let Some(profile) = self.profile.clone() else {
            return Ok(false);
        };

        let mut handled = false;
        for binding in &profile.bindings {
            if !binding.enabled {
                continue;
            }
            match binding.action_type {
                ControlActionType::Directional => {
                    if event.trigger.kind == InputTriggerKind::Key {
                        if let Some(ref dirs) = binding.direction_keys {
                            let is_dir_key = event.trigger.code == dirs.up
                                || event.trigger.code == dirs.down
                                || event.trigger.code == dirs.left
                                || event.trigger.code == dirs.right;
                            if is_dir_key {
                                handled = true;
                                self.handle_directional(binding, &event.trigger.code, event.pressed, sink)
                                    .await?;
                            }
                        }
                    }
                }
                ControlActionType::Tap => {
                    if binding.trigger == event.trigger {
                        handled = true;
                        if event.pressed {
                            self.handle_tap(binding, sink).await?;
                        }
                    }
                }
                ControlActionType::Hold => {
                    if binding.trigger == event.trigger {
                        handled = true;
                        self.handle_hold(binding, event.pressed, sink).await?;
                    }
                }
                ControlActionType::Drag => {
                    if binding.trigger == event.trigger {
                        handled = true;
                        if event.pressed {
                            self.handle_drag(binding, sink).await?;
                        }
                    }
                }
                ControlActionType::Key => {
                    if binding.trigger == event.trigger {
                        handled = true;
                        if let Some(keycode) = binding.android_keycode {
                            self.handle_android_key(binding, keycode, event.pressed, sink)
                                .await?;
                        }
                    }
                }
            }
        }

        Ok(handled)
    }

    async fn handle_tap<S: ControlSink>(
        &mut self,
        binding: &ControlBinding,
        sink: &S,
    ) -> Result<(), String> {
        let pt = self.translator.normalized_to_device(binding.x, binding.y)?;
        let Some(ptr) = self.allocate_pointer(&binding.id, pt) else {
            return Err("Maximum simultaneous touch pointers reached.".to_string());
        };
        sink.send_touch(TouchDeliveryPacket {
            action: MOTION_ACTION_DOWN,
            pointer_id: ptr.pointer_id,
            point: pt,
            pressure: u16::MAX,
        })
        .await?;
        sink.send_touch(TouchDeliveryPacket {
            action: MOTION_ACTION_UP,
            pointer_id: ptr.pointer_id,
            point: pt,
            pressure: 0,
        })
        .await?;
        self.release_pointer(&binding.id);
        Ok(())
    }

    async fn handle_hold<S: ControlSink>(
        &mut self,
        binding: &ControlBinding,
        pressed: bool,
        sink: &S,
    ) -> Result<(), String> {
        let pt = self.translator.normalized_to_device(binding.x, binding.y)?;
        if pressed {
            let Some(ptr) = self.allocate_pointer(&binding.id, pt) else {
                return Err("Maximum simultaneous touch pointers reached.".to_string());
            };
            sink.send_touch(TouchDeliveryPacket {
                action: MOTION_ACTION_DOWN,
                pointer_id: ptr.pointer_id,
                point: pt,
                pressure: u16::MAX,
            })
            .await?;
        } else if let Some(ptr) = self.release_pointer(&binding.id) {
            sink.send_touch(TouchDeliveryPacket {
                action: MOTION_ACTION_UP,
                pointer_id: ptr.pointer_id,
                point: ptr.last_point,
                pressure: 0,
            })
            .await?;
        }
        Ok(())
    }

    async fn handle_directional<S: ControlSink>(
        &mut self,
        binding: &ControlBinding,
        key_code: &str,
        pressed: bool,
        sink: &S,
    ) -> Result<(), String> {
        let dirs = binding
            .direction_keys
            .as_ref()
            .ok_or_else(|| "Missing direction keys".to_string())?;
        let state = self
            .directional_states
            .entry(binding.id.clone())
            .or_default();

        if key_code == dirs.up {
            state.up = pressed;
        }
        if key_code == dirs.down {
            state.down = pressed;
        }
        if key_code == dirs.left {
            state.left = pressed;
        }
        if key_code == dirs.right {
            state.right = pressed;
        }

        let any_active = state.any_pressed();
        let (up, down, left, right) = (state.up, state.down, state.left, state.right);

        if !any_active {
            if let Some(ptr) = self.release_pointer(&binding.id) {
                sink.send_touch(TouchDeliveryPacket {
                    action: MOTION_ACTION_UP,
                    pointer_id: ptr.pointer_id,
                    point: ptr.last_point,
                    pressure: 0,
                })
                .await?;
            }
            return Ok(());
        }

        let (nx, ny) = TouchEventTranslator::directional_offset(
            binding.x,
            binding.y,
            binding.width * 0.5,
            binding.height * 0.5,
            up,
            down,
            left,
            right,
        );
        let target_pt = self.translator.normalized_to_device(nx, ny)?;

        if let Some(existing) = self.active_pointers.get_mut(&binding.id) {
            existing.last_point = target_pt;
            let pid = existing.pointer_id;
            sink.send_touch(TouchDeliveryPacket {
                action: MOTION_ACTION_MOVE,
                pointer_id: pid,
                point: target_pt,
                pressure: u16::MAX,
            })
            .await?;
        } else {
            let center_pt = self.translator.normalized_to_device(binding.x, binding.y)?;
            let Some(ptr) = self.allocate_pointer(&binding.id, target_pt) else {
                return Err("Maximum simultaneous touch pointers reached.".to_string());
            };
            sink.send_touch(TouchDeliveryPacket {
                action: MOTION_ACTION_DOWN,
                pointer_id: ptr.pointer_id,
                point: center_pt,
                pressure: u16::MAX,
            })
            .await?;
            sink.send_touch(TouchDeliveryPacket {
                action: MOTION_ACTION_MOVE,
                pointer_id: ptr.pointer_id,
                point: target_pt,
                pressure: u16::MAX,
            })
            .await?;
        }

        Ok(())
    }

    async fn handle_drag<S: ControlSink>(
        &mut self,
        binding: &ControlBinding,
        sink: &S,
    ) -> Result<(), String> {
        let sx = binding.secondary_x.unwrap_or(binding.x);
        let sy = binding.secondary_y.unwrap_or(binding.y);
        let waypoints = TouchEventTranslator::drag_waypoints(binding.x, binding.y, sx, sy, 6);
        let start_pt = self
            .translator
            .normalized_to_device(waypoints[0].0, waypoints[0].1)?;
        let Some(ptr) = self.allocate_pointer(&binding.id, start_pt) else {
            return Err("Maximum simultaneous touch pointers reached.".to_string());
        };

        sink.send_touch(TouchDeliveryPacket {
            action: MOTION_ACTION_DOWN,
            pointer_id: ptr.pointer_id,
            point: start_pt,
            pressure: u16::MAX,
        })
        .await?;

        let step_delay = std::time::Duration::from_millis(
            (binding.drag_duration_ms as u64 / waypoints.len() as u64).max(8),
        );
        for (wx, wy) in waypoints.iter().skip(1) {
            tokio::time::sleep(step_delay).await;
            let pt = self.translator.normalized_to_device(*wx, *wy)?;
            sink.send_touch(TouchDeliveryPacket {
                action: MOTION_ACTION_MOVE,
                pointer_id: ptr.pointer_id,
                point: pt,
                pressure: u16::MAX,
            })
            .await?;
        }

        let end_pt = self
            .translator
            .normalized_to_device(waypoints.last().unwrap().0, waypoints.last().unwrap().1)?;
        sink.send_touch(TouchDeliveryPacket {
            action: MOTION_ACTION_UP,
            pointer_id: ptr.pointer_id,
            point: end_pt,
            pressure: 0,
        })
        .await?;

        self.release_pointer(&binding.id);
        Ok(())
    }

    async fn handle_android_key<S: ControlSink>(
        &mut self,
        binding: &ControlBinding,
        keycode: i32,
        pressed: bool,
        sink: &S,
    ) -> Result<(), String> {
        if pressed {
            self.active_android_keys.insert(binding.id.clone(), keycode);
            sink.send_keycode(KeyDeliveryPacket {
                action: KEY_ACTION_DOWN,
                keycode,
                repeat: 0,
                meta_state: 0,
            })
            .await
        } else if self.active_android_keys.remove(&binding.id).is_some() {
            sink.send_keycode(KeyDeliveryPacket {
                action: KEY_ACTION_UP,
                keycode,
                repeat: 0,
                meta_state: 0,
            })
            .await
        } else {
            Ok(())
        }
    }

    /// Releases every active pointer and held Android key cleanly to prevent stuck input states.
    pub async fn release_all<S: ControlSink>(&mut self, sink: &S) {
        let pointers: Vec<(String, ActivePointer)> = self.active_pointers.drain().collect();
        self.used_slots = [false; MAX_SIMULTANEOUS_POINTERS];
        self.pressed_triggers.clear();
        self.directional_states.clear();

        for (_id, ptr) in pointers {
            let _ = sink
                .send_touch(TouchDeliveryPacket {
                    action: MOTION_ACTION_UP,
                    pointer_id: ptr.pointer_id,
                    point: ptr.last_point,
                    pressure: 0,
                })
                .await;
        }

        let keys: Vec<(String, i32)> = self.active_android_keys.drain().collect();
        for (_id, keycode) in keys {
            let _ = sink
                .send_keycode(KeyDeliveryPacket {
                    action: KEY_ACTION_UP,
                    keycode,
                    repeat: 0,
                    meta_state: 0,
                })
                .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::config_store::build_default_profile;
    use crate::input::scrcpy_control::RecordingControlSink;
    use crate::input::touch_translator::DisplayGeometry;

    fn key_event(code: &str, pressed: bool) -> RawInputEvent {
        RawInputEvent {
            trigger: InputTrigger {
                kind: InputTriggerKind::Key,
                code: code.to_string(),
            },
            pressed,
        }
    }

    #[tokio::test]
    async fn executes_tap_hold_mouse_directional_and_release_all_cleanly() {
        let geom = DisplayGeometry::new(1080, 2400, "portrait").unwrap();
        let mut engine = InputMappingEngine::new(TouchEventTranslator::new(geom));
        engine.set_profile(Some(build_default_profile()));
        let sink = RecordingControlSink::default();

        // 1. Tap Space (ignores repeat press)
        assert!(engine.process_input(key_event("Space", true), &sink).await.unwrap());
        assert!(engine.process_input(key_event("Space", true), &sink).await.unwrap());
        assert!(engine.process_input(key_event("Space", false), &sink).await.unwrap());
        {
            let evs = sink.touch_events.lock().await;
            assert_eq!(evs.len(), 2);
            assert_eq!(evs[0].action, MOTION_ACTION_DOWN);
            assert_eq!(evs[1].action, MOTION_ACTION_UP);
        }

        // 2. Simultaneous Hold (KeyE) + Directional (KeyW + KeyD)
        assert!(engine.process_input(key_event("KeyE", true), &sink).await.unwrap());
        assert!(engine.process_input(key_event("KeyW", true), &sink).await.unwrap());
        assert!(engine.process_input(key_event("KeyD", true), &sink).await.unwrap());
        assert_eq!(engine.active_pointer_count(), 2);

        // 3. Mouse right click binding
        assert!(engine
            .process_input(
                RawInputEvent {
                    trigger: InputTrigger {
                        kind: InputTriggerKind::Mouse,
                        code: "MouseRight".to_string(),
                    },
                    pressed: true,
                },
                &sink,
            )
            .await
            .unwrap());

        // 4. Focus loss / disconnect release_all emits UP for both held pointers
        engine.release_all(&sink).await;
        assert_eq!(engine.active_pointer_count(), 0);
        assert!(engine.active_trigger_codes().is_empty());

        let evs = sink.touch_events.lock().await;
        let up_count = evs.iter().filter(|e| e.action == MOTION_ACTION_UP).count();
        assert_eq!(up_count, 4); // 1 tap + 1 mouse tap + 2 released holds
    }

    #[tokio::test]
    async fn ignores_disabled_bindings_and_unmapped_keys() {
        let geom = DisplayGeometry::new(1080, 2400, "portrait").unwrap();
        let mut engine = InputMappingEngine::new(TouchEventTranslator::new(geom));
        let mut profile = build_default_profile();
        profile.bindings[1].enabled = false; // Space tap disabled
        engine.set_profile(Some(profile));
        let sink = RecordingControlSink::default();

        assert!(!engine.process_input(key_event("Space", true), &sink).await.unwrap());
        assert!(!engine.process_input(key_event("KeyZ", true), &sink).await.unwrap());
        assert!(sink.touch_events.lock().await.is_empty());
    }
}
