# DroidBridge V2 — Game Profile Architecture

## 1. Profile Schema (`ControllerMappingConfig`, `schemaVersion = 1`)

Stored in SQLite `v3` `controller_mappings` table (`InputConfigStore`) with backward-compatible `#[serde(default)]` fields:

- `id`, `name`, `presetKind`, `category` (`fps` | `arcade` | `racing` | `classic` | `custom`)
- `deviceId`, `targetAppId`, `priority`, `touchLayoutProfileId`
- `deadzone`, `sensitivity`, `invertLeftY`, `invertRightY`, `triggerThreshold`, `mouseSensitivity`
- `showOverlays`, `overlayOpacity`
- `mappings: ControllerControlMapping[]`
- `schemaVersion`, `createdAtMs`, `updatedAtMs`

## 2. Default Category Presets

Seeded automatically on fresh databases (`InputConfigStore::ensure_default_profile`) without overwriting user-created profiles:
1. `preset-classic-gamepad` — Classic Gamepad (`classic`)
2. `preset-fps-shooting` — FPS / Shooting (`fps`)
3. `preset-arcade` — Arcade (`arcade`)
4. `preset-racing` — Racing (`racing`)
5. `preset-custom` — Custom Layout (`custom`)

## 3. Atomic Runtime Switching

`select_active_controller_mapping(deviceId, mappingId)`:
1. Validates the target profile (`validate_controller_mapping`).
2. Resets `UnifiedInputManager` runtime button/axis/trigger state for `deviceId`.
3. Releases any held Android keys/touch pointers for `deviceId` in `ControllerDeliveryEngine`.
4. Persists `deadzone`, `sensitivity`, and `active_profile_id` to `input_device_preferences`.
5. Never restarts `MirrorManager`, `scrcpy-server`, or `FfmpegH264Decoder`.
