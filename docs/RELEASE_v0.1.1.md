# DroidBridge v0.1.1 — Liquid Glass UI + Embedded Streaming

> **Released**: 2026-11-27  
> **Tag**: `v0.1.1`  
> **Commit**: `e705cd3`  
> **Previous release**: `v0.1.0` (commit `4668783`)

---

## 🎉 What's New

### ✨ Complete UI/UX Transformation — Adaptive Liquid Glass Design

DroidBridge has been completely redesigned with an Apple-inspired **Liquid Glass** visual language, bringing a premium desktop experience that matches the quality of the streaming engine underneath.

#### Design System
- **3-tier glass material system** — Regular, Clear, and Floating surfaces with tunable blur, opacity and border
- **Dark / Light / System themes** — toggle from the top bar; "System" follows your Windows accent automatically
- **Reduced Visual Effects mode** — one click collapses all `backdrop-filter` and animations for lower-end GPUs and accessibility
- **Full CSS token system** — consistent type scale, spacing grid, radius scale and motion easing across every screen

#### New Layout Shell
- **Collapsible sidebar** — 224 px expanded ↔ 72 px icon-only; brand mark + 5 nav items + status box
- **Persistent TopBar** — live connection status badge (USB / Wi-Fi icon), theme toggle, Reduced Visual Effects toggle
- **Confirm-disconnect dialog** — replaces browser `window.confirm` with a proper glass modal
- **Window size updated** — 1280 × 800 default, 960 × 640 minimum

#### Redesigned Views
| View | Key Changes |
|------|-------------|
| **Home** | Hero section, device cards with transport badges, DeviceStatusPanel with kv-grid |
| **Play** | Floating clear-glass toolbar above video (never over canvas), Target FPS + Actual FPS as separate pills, Smooth / Balanced / High preset selector |
| **Game Controls** | Full profile CRUD in glass modals (New / Save / Rename / Duplicate / Export / Import / Reset / Delete); drag-move/resize preserved |
| **Devices** | Android 11+ Step-by-step Wi-Fi pairing; mDNS discovery; Known Devices with forget confirmation |
| **Settings** | Appearance card (live theme + reduced effects, no Save needed); Streaming presets + fine controls; Controls & Performance card |
| **Diagnostics** | 7 collapsible accordion sections; real pipeline metrics; copy-to-clipboard JSON snapshot |

---

### 🎬 Embedded Streaming (from v0.1.0 — now with UI polish)

The Android screen renders **directly inside DroidBridge** — no separate scrcpy window.

- In-process H.264 decoder via FFmpeg avcodec-63
- WebGL2 YUV420p → RGB rendering on the main canvas
- Persistent WebSocket frame delivery with vectored writes
- Atomic performance statistics (Target FPS separate from Actual FPS)
- Smooth (720p/30fps/4Mbps) · Balanced (1080p/30fps/8Mbps) · High (1280p/60fps/16Mbps) presets

---

### ⚡ FPS Optimizations (from v0.1.0 — preserved)

- Reduced FFmpeg buffer allocation and copying
- Persistent WebSocket and WebGL2 resources (no per-frame teardown)
- Decoder reset path optimized for orientation changes
- **Performance contract**: zero `backdrop-filter` on any element overlapping the video canvas — GPU compositing stalls are eliminated

---

## 📦 Download

### Windows Desktop App

| Installer | Size | Notes |
|-----------|------|-------|
| [`DroidBridge_0.1.0_x64-setup.exe`](../../apps/desktop/src-tauri/target/release/bundle/nsis/DroidBridge_0.1.0_x64-setup.exe) | 21.24 MB | **Recommended** — NSIS one-click installer |
| [`DroidBridge_0.1.0_x64_en-US.msi`](../../apps/desktop/src-tauri/target/release/bundle/msi/DroidBridge_0.1.0_x64_en-US.msi) | 26.08 MB | MSI for enterprise / Group Policy deployment |

**Requirements**: Windows 10 1803+ (x64), WebView2 Runtime (auto-installed if missing)

---

### Android Companion App

| APK | Size | Notes |
|-----|------|-------|
| [`DroidBridge-companion-release.apk`](../../apps/android/app/build/outputs/apk/release/app-release.apk) | 10.19 MB | **Recommended** — optimized release build |
| [`DroidBridge-companion-debug.apk`](../../apps/android/app/build/outputs/apk/debug/app-debug.apk) | 15.63 MB | Debug build — for development/diagnostics |

**Requirements**: Android 8.0 Oreo (API 26) or newer  
**Target SDK**: Android 15 (API 35) · **Compile SDK**: Android 16 (API 36)

> **Note**: The companion APK is automatically installed by DroidBridge via ADB when you tap **Connect Phone**. Manual sideload is only needed if automatic installation fails.

---

## 🔧 Installation Guide

### Windows — NSIS Installer (Recommended)

1. Download `DroidBridge_0.1.0_x64-setup.exe`
2. Run the installer — Windows SmartScreen may show a warning; click **More info → Run anyway** (the binary is not yet code-signed)
3. Follow the on-screen wizard — installs to `%ProgramFiles%\DroidBridge` by default
4. Launch **DroidBridge** from the Start Menu or Desktop shortcut
5. WebView2 Runtime is bundled; if prompted to install it, accept and continue

### Windows — MSI (Enterprise)

```powershell
# Silent install
msiexec /i DroidBridge_0.1.0_x64_en-US.msi /quiet /norestart

# Silent uninstall
msiexec /x DroidBridge_0.1.0_x64_en-US.msi /quiet /norestart
```

### Android Companion — Automatic (Recommended)

1. Enable **USB Debugging** on your phone: Settings → Developer options → USB Debugging
2. Connect phone via USB
3. Open DroidBridge → **Home** → tap **Connect Phone**
4. DroidBridge detects your device, installs the companion APK automatically and launches it
5. Accept the USB debugging prompt on your phone if shown

### Android Companion — Manual Sideload

```bash
# Install via ADB
adb install -r DroidBridge-companion-release.apk

# Or via USB without ADB (enable "Install from unknown sources" on Android)
# Transfer the APK to your phone and open it in a file manager
```

### Wi-Fi Connection (Android 11+)

1. Open DroidBridge → **Devices** tab
2. Under **Pair New Device over Wi-Fi**, enter the 6-digit pairing code shown on your phone
   - On your phone: Settings → Developer options → Wireless debugging → Pair device with pairing code
3. Tap **Pair** — DroidBridge pairs and saves the device
4. Tap **Connect** — wireless streaming begins

### Wi-Fi Connection (Android 8–10)

1. Connect via USB first to establish ADB
2. In DroidBridge → **Devices**, tap **Switch to Wireless**
3. Disconnect the USB cable — streaming continues over Wi-Fi

---

## 🛡️ Verification

| Check | Result |
|-------|--------|
| TypeScript `tsc --noEmit` | ✅ 0 errors |
| Rust `cargo test --lib` | ✅ 33 passed / 0 failed / 5 ignored |
| Vite production build | ✅ 28.64 kB CSS · 344.99 kB JS |
| Zero horizontal overflow (5 viewports) | ✅ |
| Sidebar collapse 224 ↔ 72 px | ✅ |
| Dark / Light / System theme toggle | ✅ |
| Reduced Visual Effects | ✅ |
| `canvasBackdropFilter: none` (streaming guard) | ✅ |
| `frameBackdropFilter: none` (streaming guard) | ✅ |
| Target FPS + Actual FPS separate display | ✅ |

---

## ⚠️ Known Limitations

- **Physical device test**: Streaming results are from Android emulator only. Physical USB and Wi-Fi streaming on real hardware have not yet been formally measured.
- **4 GB RAM PC**: Performance on constrained memory not yet benchmarked.
- **Code signing**: Windows installer is not yet code-signed — SmartScreen warning is expected.
- **APK signing**: Release APK uses a debug keystore — not suitable for Play Store distribution.
- **High-contrast mode**: `System` theme with Windows high-contrast accessibility mode is not tested.

---

## 🔄 Upgrading from v0.1.0

No database migration required. The app stores settings as JSON inside SQLite; the two new fields (`theme`, `reduced_visual_effects`) use safe defaults and load correctly from existing databases.

Simply install the new `DroidBridge_0.1.0_x64-setup.exe` over the previous version — the installer will upgrade in place.

---

## 📋 Full Changelog

```
e705cd3  feat: Adaptive Liquid Glass UI redesign with Dark/Light/System themes and Reduced Visual Effects
4668783  chore: pre-liquid-glass checkpoint (embedded streaming + FPS optimization)
fd51853  Add Download & Installation Guide to README
e140237  Exclude core/bridge-protocol/rust/target build cache from Git tracking
4be1baf  DroidBridge V1 release (Phases 1-5)
```

---

## 🏗️ Build from Source

```powershell
# Prerequisites: Rust toolchain, Node.js 20+, Android Studio (for APK)

# Clone
git clone https://github.com/karthikeyakolli/DroidBridge.git
cd DroidBridge

# Install JS dependencies
npm --prefix apps/desktop install

# Typecheck
npm --prefix apps/desktop run typecheck

# Run Rust tests
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib -j 1

# Build Windows installer
npm --prefix apps/desktop run tauri build

# Artifacts:
#   apps/desktop/src-tauri/target/release/bundle/nsis/DroidBridge_0.1.0_x64-setup.exe
#   apps/desktop/src-tauri/target/release/bundle/msi/DroidBridge_0.1.0_x64_en-US.msi

# Build Android APK (requires Android Studio / SDK)
cd apps/android
./gradlew assembleRelease
# Output: app/build/outputs/apk/release/app-release.apk
```

---

*DroidBridge — Your Android, Connected.*
