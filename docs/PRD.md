# DroidBridge — Product Requirements Document (V1)

## 1. Product Vision

DroidBridge is a free, lightweight, local-first Windows desktop utility paired with a native Android companion app (`DroidBridge Mobile`). Without accounts, cloud relays, or subscriptions, it links a physical Android device to Windows over USB or Wi-Fi ADB, mirrors the screen using `scrcpy v5.0.1`, and translates configurable PC keyboard/mouse inputs into Android touch and key events.

## 2. V1 Functional Scope

- **Device Link (`apps/desktop` & `apps/android`)**:
  - Authoritative bundled ADB discovery (`37.0.1-15733141`), unauthorized/offline status surfacing, and multi-device selection.
  - One-click companion APK install/launch using bundled signed `droidbridge-mobile.apk` (with override support in Settings).
  - Ephemeral 6-digit pairing authentication (180s TTL, 5-attempt lockout, zero credential logging or persistence) over loopback-forwarded TCP (`127.0.0.1:38271`).
  - Live telemetry (`deviceName`, model, Android version/API level, battery level/charging state, orientation, PING/PONG RTT).
  - Automatic USB/Wi-Fi drop detection and clean forward/process teardown on disconnect or exit.

- **Screen Mirroring (`MirrorManager` + `MirrorView`)**:
  - Managed `Genymobile/scrcpy v5.0.1` native SDL3/FFmpeg window (`--no-audio --no-control`).
  - Configurable resolution (`maxSize`), FPS (`15..=120`), video bitrate, fullscreen toggle, focus action, and portrait/landscape adaptation.
  - Conservative defaults (`1280px`, `30 FPS`, `4M`) tailored for modest Windows hardware (including 4 GB RAM targets).

- **Input & Control System (`input/` + `ControlsView`)**:
  - Configurable keyboard and mouse bindings (`tap`, `hold`, `drag`, `directional` WASD pad, `key`) in Edit and Interaction modes.
  - Win32 foreground focus tracking and automatic `release_all()` safety on focus loss, mode switch, stop, or exit.
  - Local SQLite persistence (`control_profiles`, `known_devices`, `app_settings`) with JSON profile export/import validation and default restoration.

- **Wireless Connectivity (`WirelessManager` + `DevicesView` / `HomeView`)**:
  - Android 11+ Wireless Debugging (`adb mdns` discovery + `adb pair` + `adb connect` + manual host/port entry).
  - Optional Android 8.0–10 USB-bootstrapped `adb tcpip` -> `adb connect` with automatic `adb usb` restoration on disconnect.

## 3. Non-Goals / Out of Scope for V1

- User accounts, logins, cloud sync, telemetry uploads, subscriptions, or paywalls.
- Built-in Android emulator replacement or audio forwarding extensions beyond V1 video + input.
- Game-specific automated scripts, macros, or anti-cheat bypasses.
- Windows code signing via paid EV certificate (documented honestly as unsigned / SmartScreen warning in V1).
