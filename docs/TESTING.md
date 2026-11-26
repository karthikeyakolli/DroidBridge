# DroidBridge V1 — Testing & Validation Report

## 1. Automated Test Commands

### Core Protocol (`core/`)
```powershell
cd core/shared-types && npm run typecheck
cd ../bridge-protocol && npm run typecheck && npm test
cd rust && cargo test
```

### Desktop Backend & Frontend (`apps/desktop/`)
```powershell
cd apps/desktop
npm run build
cd src-tauri
cargo test
# With a live emulator or physical authorized Android device:
cargo test -- --ignored --nocapture
```

### Android Companion (`apps/android/`)
```powershell
cd apps/android
.\gradlew.bat testDebugUnitTest assembleDebug assembleRelease --no-daemon
```

---

## 2. Phase 5 Verification Matrix (2026-11-27)

> **Hardware Notice**: No physical Android handset was connected over USB or Wi-Fi during this verification run, and the build host has `~31.4 GiB` (`32,923,712 KiB`) system RAM rather than a physical `4 GB` RAM laptop. Unit, emulator, packaging, and physical-hardware statuses are separated below.

| Check Area | Verification Method / Command | Outcome | Observed Evidence |
| --- | --- | --- | --- |
| Core Shared Types | `tsc --noEmit` in `core/shared-types` | **PASS** (Unit/Typecheck) | Exit `0` |
| Core Protocol (TS) | `node --test src/protocol.test.ts` | **PASS** (Unit/Mock TCP) | `5/5` passed (encoding, invalid frames, pairing lockouts, expiry, reconnect) |
| Core Protocol (Rust) | `cargo test` in `core/bridge-protocol/rust` | **PASS** (Unit) | `3/3` passed |
| Desktop React Build | `tsc --noEmit && vite build` | **PASS** (Build) | `dist/` built cleanly (`306.66 kB` JS, `9.69 kB` CSS) |
| Desktop Rust Suite | `cargo test` in `apps/desktop/src-tauri` | **PASS** (Unit) | `31 passed; 0 failed; 2 ignored` (includes SQLite v0->v2 migration preserving profiles/devices, settings persistence, and corrupt-DB recovery) |
| Live Emulator Mirror & Input | `cargo test -- --ignored --nocapture` on `Medium_Phone` AVD | **PASS** (Emulator Tested) | `2 passed; 0 failed`: multi-touch control delivery (`1080x2400`) + portrait (`396x881`), landscape (`880x396`), `720p/60FPS`, fullscreen, clean shutdown |
| Android Companion Tests & Signed APK | `.\gradlew.bat testDebugUnitTest assembleDebug assembleRelease` + `apksigner verify` + `adb install` on `Medium_Phone` | **PASS** (Unit + Emulator Tested) | `BUILD SUCCESSFUL`; APK signed cleanly (`10,683,534` bytes), clean install & `MainActivity` launch verified (`versionCode=1`, `versionName=0.1.0`) |
| Windows MSI & NSIS Installers | `npm run tauri build` + `msiexec /a` unpack + NSIS `/S` install, launch, SQLite creation, & DB preservation check | **PASS** (Desktop Release Tested) | MSI (`26,238,976` B) unpacks EXE + `scrcpy/*` + `LICENSE.txt` + signed `droidbridge-mobile.apk`; NSIS (`22,169,220` B) installs, creates `%LOCALAPPDATA%\DroidBridge\droidbridge.db`, and preserves DB on uninstall |
| Performance Profiling | Windows 11 x64 live sampling (`Medium_Phone`) | **PASS** (Measured) | Idle `droidbridge-desktop.exe` `0.02%` CPU, `41.18 MiB` WS (`8.77 MiB` Priv) + WebView2 `377.14 MiB` WS (`177.29 MiB` Priv); `scrcpy.exe` `85.57 MiB` WS (`74.49 MiB` Priv) |
| Physical Android Device (USB + Wi-Fi + 4 GB PC) | Real phone + low-RAM PC hardware | **NOT RUN** | **Outstanding — requires physical Android device(s) and a 4 GB RAM Windows 10/11 PC.** |

---

## 3. Physical-Device Test Procedure & Outstanding Checks

Because no physical Android phone was connected to the workstation (`adb devices -l` returned empty prior to starting `Medium_Phone`), the following physical-device validations remain **Outstanding**:

1. **Physical USB Discovery, Authorization Prompt & Companion Auto-Install**: Attach a physical phone via USB, confirm RSA prompt handling (`unauthorized` -> `device`), install bundled `droidbridge-mobile.apk`, launch `DroidBridge Mobile`, pair with 6-digit PIN, inspect real battery/model telemetry, and unplug mid-session to confirm automatic desktop teardown and zero stale `adb forward` entries.
2. **Android 11+ Physical Wi-Fi Wireless Debugging**: Enable Wireless Debugging on Android 11+, test mDNS auto-discovery (`_adb-tls-pairing._tcp` / `_adb-tls-connect._tcp`) on Windows LAN, pair, connect, mirror, send touch/key controls over Wi-Fi, toggle Wi-Fi off to confirm bounded recovery (`ConnectionFailed`), and revoke authorization on Android to confirm `AuthorizationRequired`.
3. **Android 8–10 Optional Legacy USB-Bootstrapped Wi-Fi**: Connect an Android 8–10 phone over USB, enable `adb tcpip 5555` in DroidBridge Devices, unplug USB, reconnect wirelessly, and verify `adb usb` restoration on disconnect.
4. **Physical 4 GB RAM Windows 10/11 End-to-End Check**: Launch DroidBridge + scrcpy mirror + active control session on an actual 4 GB RAM Windows 10/11 system to confirm thermal stability and absence of swap thrashing alongside browser/background apps.
