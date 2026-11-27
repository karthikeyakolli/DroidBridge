# DroidBridge V1

DroidBridge is a free, lightweight Windows 10/11 desktop utility paired with **DroidBridge Mobile** (native Kotlin + Jetpack Compose Android companion) for seamless USB and Wi-Fi phone connection, an **embedded in-app Android screen viewer**, and **BlueStacks/MSI App Player-style keyboard & mouse touch controls**.

## Capabilities

- **Guided Phone Link Connection (USB & Wi-Fi)**: Authoritative `adb.exe` (`37.0.1-15733141`) discovery with automatic companion APK deployment, automatic companion launch (`--ez auto_start true`), remembered-device Wi-Fi auto-reconnect, ephemeral 6-digit pairing authentication, and real-time device telemetry (`127.0.0.1:38271`).
- **Embedded In-Window Play Screen**: Real-time Android screen rendering directly inside DroidBridge Desktop's **Play** view via `scrcpy-server v5.0.1` (`adb reverse`) -> in-process Rust FFmpeg (`avcodec-63.dll` / `avutil-61.dll`) YUV420p decode -> loopback WebSocket -> WebGL2 hardware-accelerated canvas (with Easy **Smooth** / **Balanced** / **High** presets and **Fullscreen**).
- **Game Controls Studio**: Interactive drag-and-drop touch-control overlays directly over the live phone screen (tap, hold, WASD/D-pad, swipe/drag, Android keycodes, direct canvas touch injection), profile create/rename/duplicate/export/import/reset, and overlay opacity/visibility controls.
- **Wireless Connectivity**: Android 11+ native Wireless Debugging (`adb mdns`, `adb pair`, `adb connect`, manual IP/port fallback), optional Android 8.0–10 legacy USB bootstrap (`adb tcpip`), wireless drop recovery, and SQLite-persisted device preferences.
- **Standalone Packaging & Diagnostics**: Windows x64 MSI and NSIS installers bundling `scrcpy-server v5.0.1`, FFmpeg runtime DLLs, `adb.exe`, third-party notices (`LICENSE.txt`), and the signed release `droidbridge-mobile.apk`, plus a hidden-by-default **Advanced Diagnostics** view and SQLite WAL corruption recovery.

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
3. Open **DroidBridge Desktop -> Home** and click **Connect Phone**:
   - DroidBridge automatically installs the bundled signed **DroidBridge Mobile** APK if missing (if upgrading from an older debug APK, run `adb uninstall com.droidbridge.mobile` first), launches the companion automatically, and starts pairing.
   - Or manually install **`DroidBridge-Mobile.apk`** from the release assets and enter the 6-digit code shown on your phone.
4. Click **Play Now** to stream your phone screen directly inside DroidBridge Desktop, and customize keys inside **Game Controls** (or pair over Wi-Fi in **Devices -> Pair Phone over Wi-Fi**).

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
