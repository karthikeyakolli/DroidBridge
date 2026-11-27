# DroidBridge V1 — Compatibility Matrix

## 1. Windows Desktop Requirements

| Requirement | Supported V1 Specification | Notes |
| --- | --- | --- |
| Operating System | Windows 10 (64-bit, 1809+) / Windows 11 (64-bit) | Tested on Windows 11 Home 64-bit (`10.0.26300`). |
| Architecture | `x64` (`x86_64`) | Both MSI and NSIS bundles target `x64`. |
| Runtime | Microsoft Edge WebView2 Runtime (with WebGL2) | Bundled/bootstrapped automatically by Tauri NSIS/WiX installers if missing. Embedded video renders directly onto a WebGL2 YUV420p canvas. |
| RAM Target | 4 GB RAM minimum recommended | Desktop `release` + WebView2 + in-process FFmpeg decode measured on `~31.4 GiB` Windows 11 x64 host; physical 4 GB laptop not yet benchmarked directly. |
| Bundled Toolchain | `scrcpy v5.0.1` (`scrcpy-server`, FFmpeg `avcodec-63.dll` / `avutil-61.dll`, `adb.exe 37.0.1-15733141`) + `droidbridge-mobile.apk` | No external SDK installation required for standard users. |

## 2. Android Device Compatibility

| Android Version | API Level | USB Link, Mirror & Control | Wireless Connectivity | Known Limitations |
| --- | --- | --- | --- | --- |
| **Android 11+** | API 30–36+ | **Supported** | **Native Wireless Debugging** (`adb pair` + `adb connect` + mDNS) | Wi-Fi IP/port can change on sleep or network switch; mDNS may be blocked on isolated/guest routers (use manual IP/port fallback). |
| **Android 8.0–10** | API 26–29 | **Supported** | **Optional Legacy USB Bootstrap** (`adb tcpip 5555`) | Requires initial authorized USB connection; disabled when phone reboots; blocked on some locked OEM builds. |
| **Android 7.1 & Older** | API <= 25 | **Unsupported** | **Unsupported** | Excluded (`minSdk = 26`). |

## 3. Known Limitations & Upgrade Notes

1. **Debug-to-Release APK Signature Transition**: Installing the signed release APK (`app-release.apk`) on a device that previously had a developer debug build (`app-debug.apk`) fails with `INSTALL_FAILED_UPDATE_INCOMPATIBLE`. Uninstall `com.droidbridge.mobile` first (`adb uninstall com.droidbridge.mobile`), then install the release build cleanly.
2. **Same Local Network Requirement (Wi-Fi Mode)**: Windows PC and Android device must be reachable on the same LAN without AP/client isolation blocking ephemeral Android Wireless Debugging ports.
3. **OEM Input / Display Restrictions**: Some OEM ROMs (MIUI/HyperOS, ColorOS, Harmony/EMUI) restrict simulated touch input unless *USB Debugging (Security settings)* or *Disable Permission Monitoring* is explicitly enabled in Developer Options.
4. **Unsigned Windows Installers**: Until Authenticode signing is configured in release CI, Windows SmartScreen prompts users to click *More info -> Run anyway*.
