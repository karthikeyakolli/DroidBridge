# DroidBridge Context (V1 Release)

## Current Milestone
**DroidBridge V1 — Phase 5: Optimization, Quality Assurance & Release** (complete across implementation, audit fixes, signed Android APK release build, Windows MSI/NSIS packaging, automated regression tests, and live emulator validation).

## Key Architectural Decisions
1. **Single Authoritative ADB**: Bundled `adb.exe` (`37.0.1-15733141` from `scrcpy-win64-v5.0.1.zip`) handles USB, Android 11+ `adb mdns` / `adb pair` / `adb connect`, and Android 10 `adb tcpip` cleanly without daemon version mismatches.
2. **Bundled Signed Companion APK**: `apps/desktop/src-tauri/resources/android/droidbridge-mobile.apk` is packaged inside MSI/NSIS builds so clean Windows installations can deploy `DroidBridge Mobile` without an external Android Studio checkout.
3. **Versioned SQLite WAL Store with Recovery**: `control_profiles`, `known_devices`, and `app_settings` live in `%LOCALAPPDATA%\DroidBridge\droidbridge.db` (`PRAGMA user_version = 2`), preserving user profiles and settings across application upgrades and uninstalls, and backing up damaged files before recovery.
4. **Strict Separation of Verified Scopes**: Hardware tests (physical Android handsets over USB/Wi-Fi and physical 4 GB RAM Windows laptops) remain clearly separated from emulator, mock-companion, and desktop build measurements wherever physical hardware was unavailable.
