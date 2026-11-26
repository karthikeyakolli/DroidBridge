# DroidBridge V1 — Stabilization, QA & Release Report

## 1. Scope & Objective
Phase 5 stabilized DroidBridge V1 across desktop (React + Tauri 2 + Rust), Android (`DroidBridge Mobile`), SQLite storage, bundling/packaging, performance measurement, and documentation without introducing Phase 6 scope or unnecessary rewrites.

## 2. Prioritized Audit Summary & Resolved Fixes

1. **[P0 — Resolved] Android Release Signing & Standalone Bundling**:
   - Added external/env release signing support (`keystore.properties` / `ANDROID_KEYSTORE_*`) to `apps/android/app/build.gradle.kts` with `.gitignore` protection.
   - Built and `apksigner`-verified signed `app-release.apk` (`10,683,534` B), bundled it into `apps/desktop/src-tauri/resources/android/droidbridge-mobile.apk` via `tauri.conf.json`, and updated `detect_bundled_apk` in `adb.rs` to prefer bundled release APK -> workspace release -> debug fallback.
2. **[P0 — Resolved] SQLite Schema Migrations, Settings Persistence & Corruption Recovery**:
   - Upgraded `InputConfigStore` (`apps/desktop/src-tauri/src/input/config_store.rs`) with `PRAGMA journal_mode = WAL`, `PRAGMA busy_timeout = 5000`, explicit `PRAGMA user_version = 2` migrations (`app_settings` table), `PRAGMA quick_check(1)`, and `open_file_with_recovery` (backs up corrupt files to `*.corrupt-<timestamp>` + surfaces a dismissible `startupNotice` banner in `App.tsx`).
   - Wired `ConnectionState::with_store` (`connection_manager.rs`) so desktop settings persist in SQLite across restarts instead of resetting to defaults.
3. **[P1 — Resolved] USB Disconnect Hygiene & Reactive UI Sync**:
   - Extended `list_devices` (`lib.rs`) to stop active `InputCaptureManager`, `MirrorManager`, and `ConnectionState` (excluding `loopback:` mock sessions) whenever an active USB serial unplugs or drops to `unauthorized`/`offline`.
   - Updated `App.tsx` polling so USB session state mirrors/control updates stay synchronized even when `wireless.phase !== "connected"`, and added disconnect confirmation when mirroring/controls are live.
4. **[P1/P2 — Resolved] Companion Socket & UI Copy Consistency**:
   - Enabled TCP keepalive and `tcpNoDelay` in `CompanionSessionManager.kt`.
   - Replaced stale Phase 1 UI copy in `SettingsView.tsx` and `Sidebar.tsx`, added refresh interval control (`2..=60s`) + **Reset Defaults**, and cleared transient errors on tab changes.

## 3. Measured Windows Resource Footprint

Measured on Windows 11 Home x64 (`10.0.26300`, `32,923,712 KiB` host RAM; headless `Medium_Phone` AVD):

- **Idle (`droidbridge-desktop.exe`)**: `0.02%` CPU, `41.18 MiB` Working Set (`8.77 MiB` Private) + 6 WebView2 helper processes totaling `377.14 MiB` Working Set (`177.29 MiB` Private).
- **Mirroring (`scrcpy v5.0.1` @ `1280px / 30 FPS / 4M`, `--no-audio --no-control`)**: `scrcpy.exe` `85.57 MiB` WS (`74.49 MiB` Priv), `droidbridge-desktop.exe` `0.00%` CPU, `41.31 MiB` WS (`8.97 MiB` Priv).
- **Active Input (streaming + rapid ADB touch bursts)**: `scrcpy.exe` `85.57 MiB` WS (`74.49 MiB` Priv), `droidbridge-desktop.exe` `41.31 MiB` WS (`8.97 MiB` Priv), `adb.exe` `12.12 MiB` WS.

## 4. Verification Classification

- **Implemented**: All Phase 1–5 features, SQLite v2 migration & recovery, signed APK bundling, USB/Wi-Fi teardown, MSI/NSIS packaging.
- **Unit Tested**: `core/shared-types` typecheck (`0`), `core/bridge-protocol` TS (`5/5`) & Rust (`3/3`), Desktop Vite build, Desktop Rust (`31/31`), Android `testDebugUnitTest`.
- **Emulator Tested**: `Medium_Phone` AVD — signed `app-release.apk` clean install & launch, live `scrcpy v5.0.1` streaming (portrait/landscape/720p60/fullscreen/shutdown) and live `scrcpy-server` multi-touch delivery (`2/2` ignored Rust tests), live CPU/RAM metrics.
- **Desktop Release Artifact Verified**: `DroidBridge_0.1.0_x64_en-US.msi` (`msiexec /a` verified complete tree) and `DroidBridge_0.1.0_x64-setup.exe` (silent install, launch, SQLite creation, DB preservation after uninstall; note NSIS custom-`/D=` silent uninstall exit leaves temp stub timing nuances and binaries are `NotSigned` Authenticode).
- **Physical-Device Tested (Not Verified Here)**: Real Android phone USB & Wi-Fi Wireless Debugging, physical Android 8–10 `adb tcpip`, physical OEM behavior, and physical 4 GB RAM Windows 10/11 hardware remain **Outstanding**.
