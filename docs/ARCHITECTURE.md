# DroidBridge Architecture (V1)

## Monorepo Layout

- `apps/desktop/` — Tauri 2 + React + TypeScript desktop UI (`Home`, `Mirror`, `Controls`, `Devices`, `Settings`) and Rust backend (`adb.rs`, `bridge_client.rs`, `connection_manager.rs`, `mirror_manager.rs`, `wireless_manager.rs`, `input/*`).
- `apps/desktop/src-tauri/resources/scrcpy/` — Pinned `Genymobile/scrcpy v5.0.1` Win64 distribution (`scrcpy.exe`, `scrcpy-server`, `adb.exe` `37.0.1-15733141`, FFmpeg/SDL3/USB DLLs, `LICENSE.txt`).
- `apps/desktop/src-tauri/resources/android/droidbridge-mobile.apk` — Bundled signed release build of `DroidBridge Mobile`.
- `apps/android/` — Native Kotlin + Jetpack Compose (`minSdk = 26`, `targetSdk = 35`) companion app.
- `core/shared-types/` — Canonical TypeScript interfaces and shared constants (`DEFAULT_COMPANION_PORT = 38271`, `PAIRING_CODE_LENGTH = 6`, `PAIRING_CODE_TTL_SECONDS = 180`).
- `core/bridge-protocol/` — Versioned NDJSON wire protocol (`v1.0`), schema fixtures, Node.js mock companion, and shared Rust crate (`droidbridge-protocol`).
- `docs/` — Product, architecture, compatibility, troubleshooting, testing, and release documentation.

## Core Data & Security Boundaries

1. **Single Authoritative ADB**: `detect_adb_executable` prefers bundled `resources/scrcpy/adb.exe` (`37.0.1-15733141`) and injects `ADB=<path>` into `scrcpy.exe` and `ScrcpyControlClient` so multiple ADB versions never fight over port `5037`.
2. **Loopback-Only Companion Socket**: `DroidBridge Mobile` listens exclusively on `127.0.0.1:38271` with TCP keepalive + `tcpNoDelay`. Desktop connects through `adb -s <serial> forward tcp:<local> tcp:38271` for both `usb-adb` and `wifi-adb`. Pairing credentials exist strictly in RAM.
3. **Separated Video & Control Planes**:
   - **Video**: `MirrorManager` runs `scrcpy.exe --no-audio --no-control` and tracks PID `HWND` focus, dimensions (`Texture (D3D11VA): WxH`), and fullscreen/bounds via Win32 APIs without frame-copying video into WebView2.
   - **Control**: `ScrcpyControlClient` pushes `scrcpy-server v5.0.1` (`tunnel_forward=true video=false audio=false control=true`) and writes 32-byte `INJECT_TOUCH_EVENT` and 14-byte `INJECT_KEYCODE` frames translated by `TouchEventTranslator` & `InputMappingEngine` from Win32 `WH_KEYBOARD_LL`/`WH_MOUSE_LL` hooks gated by `EVENT_SYSTEM_FOREGROUND`.
4. **Versioned SQLite Storage (`config_store.rs`)**:
   - Stored at `%LOCALAPPDATA%\DroidBridge\droidbridge.db` with `PRAGMA journal_mode = WAL`, `PRAGMA synchronous = NORMAL`, and `PRAGMA busy_timeout = 5000`.
   - `PRAGMA user_version` manages explicit migrations: `v1` (`control_profiles`, `known_devices`) -> `v2` (`app_settings`).
   - `open_file_with_recovery` runs `PRAGMA quick_check(1)`, backs up corrupt files to `droidbridge.db.corrupt-<timestamp>`, initializes a clean DB, and surfaces a dismissible UI startup notice rather than silently dropping edits into memory.
5. **Lifecycle & Unplug Cleanup**:
   - `list_devices` monitors both `wireless.sync_health_with_devices` and active USB session authorization; unexpected disconnects stop `InputCaptureManager`, `MirrorManager`, and `ConnectionState` (cleaning port forwards).
   - `RunEvent::Exit` / `ExitRequested` triggers `stop_blocking_on_exit()` on input and mirror managers plus session/wireless cleanup.
