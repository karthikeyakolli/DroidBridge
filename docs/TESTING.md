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

## 2. UX Revamp & Release Verification Matrix (2026-11-27)

> **Hardware Notice**: No physical Android handset was connected over USB or Wi-Fi during this verification run, and the build host has `~31.4 GiB` (`32,923,712 KiB`) system RAM rather than a physical `4 GB` RAM laptop. Unit, emulator, packaging, and physical-hardware statuses are separated below.

| Check Area | Verification Method / Command | Outcome | Observed Evidence |
| --- | --- | --- | --- |
| Core Shared Types | `tsc --noEmit` in `core/shared-types` | **PASS** (Unit/Typecheck) | Exit `0` |
| Core Protocol (TS) | `node --test src/protocol.test.ts` | **PASS** (Unit/Mock TCP) | `5/5` passed (encoding, invalid frames, pairing lockouts, expiry, reconnect) |
| Core Protocol (Rust) | `cargo test -j 1` in `core/bridge-protocol/rust` | **PASS** (Unit) | `3/3` passed |
| Desktop React Build | `tsc --noEmit && vite build` | **PASS** (Build) | `dist/` built cleanly (`325.90 kB` JS, `11.97 kB` CSS) |
| Desktop Rust Suite | `cargo test --lib -j 1` in `apps/desktop/src-tauri` | **PASS** (Unit) | `33 passed; 0 failed; 3 ignored` (includes `video_decoder` scrcpy header & dynamic `[0x80000000 \| w \| h]` resize parser, SQLite v0->v2 migration, profile CRUD, and wireless recovery) |
| Live Emulator Streaming & Control | `cargo test --lib -j 1 -- --ignored --nocapture` (`live_acceptance_sustained_streaming_and_connection`, `live_adb_streaming_orientation_fullscreen_and_disconnect`, `live_adb_scrcpy_control_delivery_multitouch_and_cleanup`) | **PASS** (Emulator + Continuous Streaming Tested) | `124s` continuous stream (`62s` portrait `576x1280`: `602` pkts, `602` dec, `0` black, `591` WS frames, `9.71` avg FPS [`2..18`], `13` coalesced drops, `0` interruptions; `62s` landscape `1280x576`: `744` pkts, `743` dec, `0` black, `729` WS frames, `11.98` avg FPS [`6..19`], `14` coalesced drops, `0` interruptions; `0` WS errors); Connect Phone auto-install + `--ez auto_start true` + live PIN pairing (`ping=24ms`); multi-touch control + clean stop/reconnect (`adb forward --list` & `adb reverse --list` empty) |
| Clean-Install WebView2 Embedded Viewer | Silent NSIS install (`DroidBridge-Setup.exe /S`) + CDP live UI verification on `Medium_Phone` | **PASS** (Clean-Install + Emulator Tested) | Clean install (`exit 0`), live pairing (`279663`), `EmbeddedPhoneScreen` WebGL2 `<canvas>` (`576x1280` -> `1280x576` landscape, `60/121` non-black grid points across `11` color buckets, `94` pkts / `93` decoded / `93` visible / `81` WebGL2 frames), direct pointer swipe & key dispatch, `0` external `scrcpy.exe`, `droidbridge.db` preserved on uninstall (`Note`: forced kill after 10s CDP wait on `CloseMainWindow` left active tunnels behind when killed abnormally) |
| Active Streaming & Idle Footprint | Clean-installed `droidbridge-desktop.exe` + WebView2 live sampling (`Medium_Phone`) | **PASS** (Measured) | Idle: desktop `41.41 MiB` WS (`9.65 MiB` Priv) + WebView2 `128.29 MiB` WS (`36.75 MiB` Priv). Active Embedded Stream + FFmpeg Decode + WebGL2: desktop `50.30 MiB` WS (`18.75 MiB` Priv, `0.21%` CPU) + WebView2 `139.45 MiB` WS (`40.00 MiB` Priv, `0.14%` CPU) |
| Windows MSI, NSIS & ZIP Integrity | `npm run tauri build`, `msiexec /a` unpack, SHA-256 verification, & ZIP round-trip | **PASS** (Desktop Release Tested) | MSI (`25.13 MiB`) & NSIS (`21.21 MiB`) match `finalRelease/` SHA-256 hashes identically; MSI unpacks EXE (`14,325,248` B), FFmpeg DLLs (`avcodec-63.dll`, `avutil-61.dll`), `scrcpy-server`, `adb.exe`, and signed `droidbridge-mobile.apk` (`10,683,534` B); ZIP extracted all `14` files cleanly |
| Physical Android Device (USB + Wi-Fi + 4 GB PC) | Real phone + low-RAM PC hardware | **NOT RUN** | **Outstanding — requires physical Android device(s) and a 4 GB RAM Windows 10/11 PC.** |

---

## 3. Physical-Device Test Procedure & Outstanding Checks

Because no physical Android phone was connected to the workstation (`adb devices -l` returned empty prior to starting `Medium_Phone`), the following physical-device validations remain **Outstanding**:

1. **Physical USB Discovery, Authorization Prompt & Companion Auto-Install**: Attach a physical phone via USB, confirm RSA prompt handling (`unauthorized` -> `device`), install bundled `droidbridge-mobile.apk`, launch `DroidBridge Mobile`, pair with 6-digit PIN, inspect real battery/model telemetry, and unplug mid-session to confirm automatic desktop teardown and zero stale `adb forward` entries.
2. **Android 11+ Physical Wi-Fi Wireless Debugging**: Enable Wireless Debugging on Android 11+, test mDNS auto-discovery (`_adb-tls-pairing._tcp` / `_adb-tls-connect._tcp`) on Windows LAN, pair, connect, mirror, send touch/key controls over Wi-Fi, toggle Wi-Fi off to confirm bounded recovery (`ConnectionFailed`), and revoke authorization on Android to confirm `AuthorizationRequired`.
3. **Android 8–10 Optional Legacy USB-Bootstrapped Wi-Fi**: Connect an Android 8–10 phone over USB, enable `adb tcpip 5555` in DroidBridge Devices, unplug USB, reconnect wirelessly, and verify `adb usb` restoration on disconnect.
4. **Physical 4 GB RAM Windows 10/11 End-to-End Check**: Launch DroidBridge + scrcpy mirror + active control session on an actual 4 GB RAM Windows 10/11 system to confirm thermal stability and absence of swap thrashing alongside browser/background apps.
