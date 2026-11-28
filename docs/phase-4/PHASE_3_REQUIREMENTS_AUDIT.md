# DroidBridge V2 — Phase 3 Requirements Audit

> **Audit baseline:** `4244b9f` + Phase 4 fixes  
> **Statuses used:** `VERIFIED` · `PARTIALLY VERIFIED` · `NOT VERIFIED` · `HARDWARE PENDING`

---

## 1. Software Defects Found & Fixed During Audit

1. **Source-disable cleanup gap (`controller_delivery.rs` & `unified_manager.rs`):**
   - *Before:* Calling `set_source_toggles` to disable an active input source (e.g., `windowsGamepad = false`) left pressed keys/touches active on Android and left `UnifiedInputManager`'s `pressed_buttons` state stale.
   - *Fix:* Added `UnifiedInputManager::reset_device_runtime_state` and `ControllerDeliveryEngine::set_source_toggles_and_cleanup`, wired into `lib.rs::set_input_source_toggles`. Verified by `delivers_mapped_touch_and_isolates_multi_device_cleanup`.
2. **AnalogStick X/Y pointer split (`controller_delivery.rs`):**
   - *Before:* `LeftStickX` and `LeftStickY` allocated two separate touch pointers.
   - *Fix:* Paired `(LeftStickX, LeftStickY)` and `(RightStickX, RightStickY)` into a single touch pointer `(cx + lx*r, cy - ly*r)`. Verified by `pairs_analog_stick_xy_into_single_touch_pointer`.
3. **Controller delivery display geometry sync (`lib.rs`):**
   - *Before:* `ControllerDeliveryEngine`'s `TouchEventTranslator` remained at default `1080×2400 portrait` if orientation changed.
   - *Fix:* `get_mirror_status` and `start_mirroring` now sync `delivery.set_display_geometry(w, h, orientation)` from `MirrorManager`.

---

## 2. Phase 3 Verification Matrix

| Requirement | Implementation Evidence | Automated Test | Status | Remaining Work |
|---|---|---|---|---|
| **Unified Input Manager** | | | | |
| Device registration & removal | `unified_manager.rs`: `register_device`, `remove_device` | `unified_manager::tests::manages_registration_dedup_disconnect_reconnect_and_multi_source` | **VERIFIED** | — |
| Device identity & source tracking | `InputDeviceInfo`, `InputSourceKind`, `InputTransportKind` | `unified_manager::tests::manages_registration_dedup_disconnect_reconnect_and_multi_source` | **VERIFIED** | — |
| Event ID & button deduplication | `seen_event_ids` ring + `pressed_buttons` check | `unified_manager::tests::manages_registration_dedup_disconnect_reconnect_and_multi_source` | **VERIFIED** | — |
| Axis & trigger normalization + deadzone | `normalize_axis`, `normalize_trigger` | `unified_manager::tests::normalizes_axes_triggers_and_deadzones` | **VERIFIED** | — |
| SQLite v3 persistence & backward compat | `config_store.rs`: `v3` tables + presets | `config_store::tests::seeds_and_persists_controller_mappings_and_device_preferences` | **VERIFIED** | — |
| **Controller Delivery Engine** | | | | |
| Source isolation & disable cleanup | `set_source_toggles_and_cleanup`, `reset_device_runtime_state` | `controller_delivery::tests::delivers_mapped_touch_and_isolates_multi_device_cleanup` | **VERIFIED** | — |
| Per-device pointer slots & key ownership | `CONTROLLER_POINTER_BASE_ID` (1100..1115), `(device_id, control)` map | `controller_delivery::tests::delivers_mapped_touch_and_isolates_multi_device_cleanup` | **VERIFIED** | — |
| AnalogStick X/Y pairing to touch | Paired `(LeftStickX, LeftStickY)` / `(RightStickX, RightStickY)` | `controller_delivery::tests::pairs_analog_stick_xy_into_single_touch_pointer` | **VERIFIED** | — |
| Geometry sync on orientation change | `lib.rs`: `get_mirror_status`, `start_mirroring` -> `set_display_geometry` | `touch_translator::tests::maps_exact_corners_and_handles_dynamic_dimension_switches` | **PARTIALLY VERIFIED** | Live rotation with physical controller |
| **Windows Controller** | | | | |
| XInput dynamic load & 4-slot diffing | `windows_gamepad.rs`: `DynamicXInput`, `diff_xinput_states` | `windows_gamepad::tests::diffs_xinput_buttons_axes_and_triggers_accurately` | **HARDWARE PENDING** | Test with physical XInput gamepad |
| Non-XInput generic HID / DualSense | XInput only (`xinput1_4.dll` / `xinput9_1_0.dll`) | — | **PARTIALLY VERIFIED** | Generic HID / RawInput deferred |
| **Android Controller & Phone Controller** | | | | |
| Android HID discovery & Key/Motion | `AndroidGamepadManager.kt` | `AndroidGamepadManagerTest.kt` | **HARDWARE PENDING** | Test with USB/BT gamepad on Android |
| Phone Controller UI & presets | `PhoneControllerScreen.kt` | `assembleDebug` compiles | **HARDWARE PENDING** | Interactive touch test on phone APK |
| Foreground Service lifecycle | `ControllerForegroundService.kt`, `AndroidManifest.xml` | `assembleDebug` compiles | **HARDWARE PENDING** | Background test on Android 13+ |
| **Bridge Protocol & UI** | | | | |
| `POLL_CONTROLLER_EVENTS` / `CONTROLLER_EVENTS` | `core/bridge-protocol`, `bridge_client.rs`, `CompanionSessionManager.kt` | `droidbridge_protocol` (3/3) | **PARTIALLY VERIFIED** | Live USB/Wi-Fi companion poll check |
| Controller Studio, Tester & Mapping UI | `ControllerStudioPanel.tsx`, `ControlsView.tsx` | `tsc --noEmit && vite build` | **PARTIALLY VERIFIED** | Interactive GUI click-through |
