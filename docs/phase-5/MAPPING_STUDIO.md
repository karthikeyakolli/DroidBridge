# DroidBridge V2 — Mapping Studio

## Features Implemented (`ControllerStudioPanel.tsx` + `unified_manager.rs`)

- **Profile Management:** Create, Rename, Duplicate, Delete (with `GlassDialog` confirmation; prevents deleting the last remaining profile), Export JSON (clipboard), Import JSON (schema & bounds validated).
- **Rule Editor:** Map any standard control (`ButtonSouth/East/West/North`, `Left/RightShoulder`, `Left/RightTrigger`, `Start/Select`, `Dpad*`, `Left/RightStick*`) to `Touch Tap`, `Touch Hold`, `Android Key`, `Analog Stick`, or `Trigger Touch`.
- **Interactive Input Detection:** Clicking **Detect** starts an 8-second countdown with **Cancel** support; pressing any button on the active controller auto-assigns that control.
- **Conflict & Bounds Validation:** `validate_controller_mapping` flags duplicate control assignments and rejects out-of-range `[0.0..=1.0]` coordinates or invalid `schemaVersion` / `deadzone` / `sensitivity`.
