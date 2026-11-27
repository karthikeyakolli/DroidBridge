# DroidBridge Architecture (V1 + UX Revamp)

## Monorepo Layout

- `apps/desktop/` — Tauri 2 + React + TypeScript desktop UI (`Home`, `Play`, `Game Controls`, `Devices`, `Settings`, `Advanced Diagnostics`) and Rust backend (`adb.rs`, `bridge_client.rs`, `connection_manager.rs`, `mirror_manager.rs`, `video_decoder.rs`, `wireless_manager.rs`, `input/*`).
- `apps/desktop/src-tauri/resources/scrcpy/` — Pinned `Genymobile/scrcpy v5.0.1` Win64 distribution (`scrcpy-server`, `adb.exe` `37.0.1-15733141`, FFmpeg `avcodec-63.dll` / `avutil-61.dll`, fallback `scrcpy.exe`, `LICENSE.txt`).
- `apps/desktop/src-tauri/resources/android/droidbridge-mobile.apk` — Bundled signed release build of `DroidBridge Mobile`.
- `apps/android/` — Native Kotlin + Jetpack Compose (`minSdk = 26`, `targetSdk = 35`) companion app with process-lifetime `CompanionSessionHolder` (survives configuration/rotation changes) and simplified `Connect` / `Status` / `Help` screens.
- `core/shared-types/` — Canonical TypeScript interfaces and shared constants (`DEFAULT_COMPANION_PORT = 38271`, `PAIRING_CODE_LENGTH = 6`, `PAIRING_CODE_TTL_SECONDS = 180`).
- `core/bridge-protocol/` — Versioned NDJSON wire protocol (`v1.0`), schema fixtures, Node.js mock companion, and shared Rust crate (`droidbridge-protocol`).
- `docs/` — Product, connectivity/streaming root-cause audit (`CONNECTIVITY_AND_STREAMING_AUDIT.md`), architecture, compatibility, troubleshooting, testing, and release documentation.

## Core Data & Security Boundaries

1. **Single Authoritative ADB & Guided Auto-Connect**: `detect_adb_executable` prefers bundled `resources/scrcpy/adb.exe` (`37.0.1-15733141`) so multiple ADB versions never fight over port `5037`. `smart_connect_device` inspects authorization, installs `droidbridge-mobile.apk` automatically when missing, sets up `adb forward`, launches `MainActivity` with `--ez auto_start true` so Android binds `127.0.0.1:38271` automatically, and completes the `HELLO` handshake. `auto_connect_known_wireless` attempts silent reconnection to known Wi-Fi endpoints at launch.
2. **Loopback-Only Companion Socket**: `DroidBridge Mobile` listens exclusively on `127.0.0.1:38271` inside a process-scoped `CompanionSessionHolder` with TCP keepalive + `tcpNoDelay`. Desktop connects through `adb -s <serial> forward tcp:<local> tcp:38271` for both `usb-adb` and `wifi-adb`. Pairing credentials exist strictly in RAM.
3. **Embedded In-Window Video & Separated Control Planes**:
   - **Embedded Video Pipeline (`mirror_manager.rs` + `video_decoder.rs` + `EmbeddedPhoneScreen.tsx`)**:
     1. Rust wakes the phone screen if needed (`wake_screen`), pushes `scrcpy-server v5.0.1`, opens `adb reverse localabstract:scrcpy_<scid> tcp:<stream_port>`, and starts `scrcpy-server` (`video=true`, `control=false`, `audio=false`).
     2. Rust parses `scrcpy` v5 wire headers (`64B device name + 16B codec/resolution header` and `12B packet meta`) and decodes H.264/HEVC in-process via dynamically loaded FFmpeg 8 (`avutil-61.dll` + `avcodec-63.dll`) into planar YUV420p (`DBV1` compact binary frames), computing real non-black frame telemetry. Decoder state resets cleanly whenever mid-stream SPS/PPS configuration packets indicate an orientation/resolution transition.
     3. `MirrorPhase::Streaming` is entered **only** after `frames_decoded >= 1` (preventing false streaming states on blank surfaces). Frames stream over an internal loopback RFC 6455 WebSocket (`127.0.0.1:<ws_port>`) directly to `EmbeddedPhoneScreen` WebGL2 YUV420p shaders inside DroidBridge's **Play** and **Game Controls Studio** tabs.
   - **Control**: `ScrcpyControlClient` pushes `scrcpy-server v5.0.1` (`tunnel_forward=true video=false audio=false control=true`) and writes 32-byte `INJECT_TOUCH_EVENT` and 14-byte `INJECT_KEYCODE` frames translated by `TouchEventTranslator` & `InputMappingEngine`, plus direct click/drag touch injection from the embedded canvas and Win32 global hooks gated on DroidBridge foreground focus (`win32_hooks::is_pid_foreground`).
4. **Versioned SQLite Storage (`config_store.rs`)**:
   - Stored at `%LOCALAPPDATA%\DroidBridge\droidbridge.db` with `PRAGMA journal_mode = WAL`, `PRAGMA synchronous = NORMAL`, and `PRAGMA busy_timeout = 5000`.
   - `PRAGMA user_version` manages explicit migrations: `v1` (`control_profiles`, `known_devices`) -> `v2` (`app_settings`).
   - `open_file_with_recovery` runs `PRAGMA quick_check(1)`, backs up corrupt files to `droidbridge.db.corrupt-<timestamp>`, initializes a clean DB, and surfaces a dismissible UI startup notice rather than silently dropping edits into memory.
5. **Lifecycle & Unplug Cleanup**:
   - `list_devices` monitors both `wireless.sync_health_with_devices` and active USB session authorization; unexpected disconnects stop `InputCaptureManager`, `MirrorManager`, and `ConnectionState` (cleaning `adb reverse` and `adb forward`).
   - `RunEvent::Exit` / `ExitRequested` triggers synchronous `stop_blocking_on_exit()` on input and mirror managers plus session/wireless cleanup so no orphan `scrcpy-server` processes or tunnels remain.
