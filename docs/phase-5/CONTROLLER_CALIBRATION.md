# DroidBridge V2 — Controller Calibration

## Pipeline

1. **Rust-Side Polling & Normalization:** `windows_gamepad.rs` (XInput 60 Hz) and `AndroidGamepadManager.kt` / `PhoneControllerScreen.kt` (USB/Wi-Fi poll) feed `ControllerDeliveryEngine::ingest_and_deliver` + `UnifiedInputManager::process_event`.
2. **Calibration Parameters (per-profile & per-device):**
   - `deadzone` (`0.0..=0.9`, default `0.12`)
   - `sensitivity` (`0.1..=4.0`, default `1.0`)
   - `invertLeftY` / `invertRightY` (`bool`)
   - `triggerThreshold` (`0.01..=0.95`, default `0.15`)
3. **Throttled UI Telemetry:** `ControllerLiveState` exposes `rawAxes`, `axes` (normalized), `rawTriggers`, `triggers`, and `pressedButtons`. `ControllerStudioPanel` polls at `150 ms` (~6.7 Hz) only when open, never flooding React on raw 60 Hz analog samples.
4. **Restore Defaults:** Resets calibration fields to `0.12` deadzone, `1.0×` sensitivity, `false` Y-inversion, `0.15` trigger threshold.
