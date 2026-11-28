# DroidBridge V2 — Phase 5 Test & Build Results

## 1. Automated Verification

| Suite | Command | Result | Details |
|---|---|---|---|
| **Frontend Unit Tests** | `node --test src/utils/coordinateTransform.test.ts src/types/playerIpc.test.ts` | **PASS (7/7)** | 246.9 ms |
| **Frontend Build & Typecheck** | `npm run build` (`tsc --noEmit && vite build`) | **PASS** | 0 TS errors; built in 3.38 s (`dist/assets/index-PCkqUO3i.js` 396.46 kB) |
| **Rust Protocol Tests** | `cargo test -p droidbridge-protocol` | **PASS (3/3)** | Envelope codec & fixtures |
| **Rust Desktop Library Tests** | `cargo test --lib -- --test-threads=1` | **PASS (45/45, 6 ignored)** | 2.34 s; 6 live-ADB tests ignored; includes `unified_manager::tests::validates_duplicates_renames_exports_imports_and_deletes_profiles` and `config_store::tests::seeds_and_persists_controller_mappings_and_device_preferences` |
| **Rust Binary Check** | `cargo check --bins` | **PASS** | Exit code 0 |
| **Android Build & Tests** | `.\gradlew.bat testDebugUnitTest assembleDebug` | **PASS (Phase 4 baseline)** | No Android files modified in Phase 5 |

## 2. Hardware / Interactive GUI Pending

- Physical Windows XInput controller calibration & live mapping test
- Physical Android HID gamepad & Phone Controller APK live session
- Interactive Windows GUI click-through (Profile CRUD, Detect Input, Touch Layout drag/drop, DPI `100%–200%`, Player close/reopen)
