# DroidBridge V2 — Phase 4 Test & Build Results

## 1. Automated Tests

| Suite | Command | Result | Details |
|---|---|---|---|
| **Frontend TS Unit Tests** | `node --test src/utils/coordinateTransform.test.ts src/types/playerIpc.test.ts` | **PASS (7/7)** | 259.6 ms; covers letterboxing, DPI `100%–200%`, pointer-lock, `isValidDashboardCommand`, `createPlayerEvent` |
| **Frontend Build & Typecheck** | `npm run build` (`tsc --noEmit && vite build`) | **PASS** | 0 TS errors; built in 3.50 s (`dist/assets/index-JeFPix2a.js` 387.89 kB) |
| **Rust Protocol Crate** | `cargo test -p droidbridge-protocol` | **PASS (3/3)** | Envelope codec, version check, shared JSON fixtures |
| **Rust Desktop Library** | `cargo test --lib -- --test-threads=1` | **PASS (44/44, 6 ignored)** | 2.25 s; includes new `set_source_toggles_and_cleanup` & `pairs_analog_stick_xy_into_single_touch_pointer` tests |
| **Rust Binary Check** | `cargo check --bins` | **PASS** | Exit code 0 |
| **Android Unit Tests & APK** | `.\gradlew.bat testDebugUnitTest assembleDebug` | **PASS** | `BUILD SUCCESSFUL` (44 tasks, includes `AndroidGamepadManagerTest`) |

## 2. Prior Live Hardware & Emulator Benchmarks (Baseline Reference)

- **Physical phone (`NRROFERSDAIBUWPJ`, `2412DPC0AI`, `1220×2712`):**
  - `live_v2_player_two_ws_acceptance`: 1-WS `23.67 FPS` (`355` frames / 15s), 2-WS `18.27` & `18.40 FPS` (`ws_errors=0`), reopen WS2 `28.8 FPS`.
  - `live_adb_scrcpy_control_delivery_multitouch_and_cleanup`: **PASS** (`1220×2712`).
- **Pending Hardware / Interactive GUI Checks:**
  - Physical Windows XInput gamepad + physical Android HID gamepad + Phone Controller APK live session.
  - Interactive Windows GUI click-through (mouse accuracy across DPI, fullscreen/Esc, drag outside frame, 2-window extended memory).
