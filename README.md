# DroidBridge V1

DroidBridge is a free, lightweight Windows 10/11 desktop utility paired with a native Android companion application (**DroidBridge Mobile**) for establishing trusted USB and Wireless ADB device links, low-latency screen mirroring, and configurable keyboard/mouse-to-touch input controls.

## Capabilities

- **Device Link (USB & Wireless ADB)**: Authoritative `adb.exe` (`37.0.1-15733141`) discovery, one-click companion installation & launch, ephemeral 6-digit pairing authentication, and real-time device telemetry over a local loopback NDJSON v1.0 protocol (`127.0.0.1:38271`).
- **Screen Mirroring**: Real-time USB and Wi-Fi screen streaming powered by bundled official `Genymobile/scrcpy v5.0.1` with conservative hardware-friendly defaults (`1280px`, `30 FPS`, `4M`).
- **Input & Control System**: Configurable keyboard and mouse bindings (tap, hold, drag, directional keys, Android keycodes), normalized visual layout editor, JSON export/import, and persistent `scrcpy-server v5.0.1` touch/key injection.
- **Wireless Connectivity**: Android 11+ native Wireless Debugging (`adb mdns`, `adb pair`, `adb connect`, manual IP/port fallback), optional Android 8.0–10 legacy USB bootstrap (`adb tcpip`), wireless drop & revoked-authorization recovery, and SQLite-persisted device preferences.
- **Standalone Packaging & Recovery**: Windows x64 MSI and NSIS installers bundling `scrcpy v5.0.1`, `adb.exe`, third-party notices (`LICENSE.txt`), and the signed release `droidbridge-mobile.apk`, backed by versioned SQLite WAL storage with automatic corruption backup and recovery.

## Android Version Compatibility

- **Android 11+ (API 30+)**: Full USB support + native Wireless Debugging (separate pairing/connection endpoints + mDNS discovery where supported).
- **Android 8.0–10 (API 26–29)**: Full USB support; optional legacy Wi-Fi mode requires an initial authorized USB cable (`adb tcpip`) and is subject to OEM restrictions.
- **Android < 8.0**: Unsupported (`minSdk = 26`).

## Download & Installation Guide

Download the latest release packages from [Releases](https://github.com/karthikeyakolli/DroidBridge/releases):

### 1. Windows Desktop Installation
1. Download **`DroidBridge-Setup.exe`** (recommended for most users) or **`DroidBridge.msi`**.
   - Optional checksum check in PowerShell:
     ```powershell
     Get-FileHash .\DroidBridge-Setup.exe -Algorithm SHA256
     ```
2. Double-click **`DroidBridge-Setup.exe`** and complete the setup wizard.
   - *SmartScreen note*: Because V1 installers are not Authenticode code-signed, Windows Defender SmartScreen may display *"Windows protected your PC"*. Click **More info -> Run anyway** after verifying against `SHA256SUMS.txt`.
3. Launch **DroidBridge** from the Start Menu or Desktop shortcut. No external Android SDK, scrcpy, Rust, or Node.js installation is required (`scrcpy v5.0.1`, `adb.exe 37.0.1`, required DLLs, and `droidbridge-mobile.apk` are bundled).

### 2. Android Companion Installation & First Connection
1. On your phone, open **Settings -> About phone**, tap **Build number** 7 times, then enable **Developer options -> USB debugging**.
2. Connect the phone to your PC via a data-capable USB cable and accept **Allow USB debugging?**.
3. Open **DroidBridge Desktop -> Devices**:
   - Click **Install Companion** to push the bundled signed APK automatically, or manually install **`DroidBridge-Mobile.apk`** from the release assets (if upgrading from an older debug APK, run `adb uninstall com.droidbridge.mobile` first).
4. Open **DroidBridge Mobile** on your phone and tap **Start Companion Session** to generate a 6-digit temporary pairing code.
5. Click **Connect** in DroidBridge Desktop, enter the 6-digit code, and switch to **Mirror** or **Controls** (or pair over **Wi-Fi** on Android 11+ via **Devices -> Wireless Debugging**).

## Build & Run Commands

**Core Protocol (`core/`):**
```powershell
cd core/shared-types && npm install && npm run typecheck
cd ../bridge-protocol && npm install && npm run typecheck && npm test
cd rust && cargo test
```

**Android Companion (`apps/android/`):**
```powershell
cd apps/android
.\gradlew.bat testDebugUnitTest assembleDebug assembleRelease --no-daemon
```
> Signed release builds read signing parameters from untracked `apps/android/keystore.properties` or environment variables (`ANDROID_KEYSTORE_PATH`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`). Private keystores are never committed to Git.

**Windows Desktop & Installers (`apps/desktop/`):**
```powershell
cd apps/desktop
npm install
npm run build
cd src-tauri
cargo test
cd ..
npm run tauri dev
npm run tauri build
```

## Documentation Index

- [Product Requirements](docs/PRD.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Project Context](docs/CONTEXT.md)
- [Execution Plan](docs/PLAN.md)
- [Testing & Validation](docs/TESTING.md)
- [Release Checklist](docs/RELEASE_CHECKLIST.md)
- [Compatibility Matrix](docs/COMPATIBILITY.md)
- [Troubleshooting Guide](docs/TROUBLESHOOTING.md)
- [V1 Release Report](docs/RELEASE_REPORT.md)
