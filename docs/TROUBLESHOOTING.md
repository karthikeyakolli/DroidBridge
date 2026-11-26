# DroidBridge V1 — Troubleshooting Guide

## 1. Device Not Detected Over USB

- **Symptom**: ADB shows 0 devices after plugging in the USB cable.
- **Checks**:
  1. Confirm **Developer Options** and **USB Debugging** are enabled on the phone.
  2. Switch the phone USB mode from *Charging only* to *File Transfer (MTP)* if required by the OEM.
  3. Try a direct motherboard/laptop USB port and a data-capable cable (charge-only cables never enumerate ADB).
  4. Verify Google/OEM USB drivers in Windows Device Manager if Android appears with a warning triangle.

## 2. Device Stuck in `unauthorized` State

- **Symptom**: Device appears in **Devices** with `Unauthorized` badge, or wireless connect reports `AuthorizationRequired`.
- **Resolution**:
  1. Unlock the phone screen and accept the *"Allow USB debugging?"* RSA fingerprint prompt (check *Always allow from this computer*).
  2. If no prompt appears, open **Developer Options -> Revoke USB debugging authorizations**, reconnect, and accept the new prompt.

## 3. Companion APK Installation Fails (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`)

- **Symptom**: Installing the V1 release companion fails because an older debug APK was previously installed with a different signing certificate.
- **Resolution**:
  1. Uninstall the existing **DroidBridge Mobile** app on the phone (or run `adb uninstall com.droidbridge.mobile`).
  2. Click **Install Companion** in DroidBridge Desktop **Devices** (or run `adb install droidbridge-mobile.apk`).

## 4. Companion Connection Refused / Timed Out

- **Symptom**: `Failed connecting to companion... Ensure DroidBridge Mobile is open`.
- **Checks**:
  1. Open **DroidBridge Mobile** on the phone and tap **Start Companion Session**.
  2. Verify the companion shows **Listening on 127.0.0.1:38271** (or matches the Remote Port configured in **Settings**).
  3. If switching between two ADB binaries externally (e.g., Android Studio), close or align them — DroidBridge uses its bundled `adb.exe` (`37.0.1`) by default.

## 5. Wireless Debugging Cannot Pair or Connect

- **Symptom**: `adb mdns` finds zero services, or `adb pair` / `adb connect` fails.
- **Checks**:
  1. Confirm Windows and the Android phone are on the same Wi-Fi SSID (guest Wi-Fi / AP isolation blocks peer-to-peer LAN traffic and mDNS).
  2. In Android **Settings -> Developer Options -> Wireless Debugging**, note that the **pairing port** (inside *Pair device with pairing code*) is different from the **connection port** shown on the main Wireless Debugging screen.
  3. If mDNS doesn't populate automatically on Windows, enter the phone's IP address and port manually in DroidBridge **Devices**.

## 6. Controls Not Responding or Stuck Keys

- **Checks**:
  1. Make sure Control Mode in **Controls** is switched to **Interaction Mode** (not *Edit Mode*) AND the native `scrcpy` viewer window is focused in the foreground.
  2. Click **Release All** (or click away from the mirror window) if any held pointer needs immediate reset.
  3. On Xiaomi/Redmi/POCO/Oppo/Vivo devices, check Developer Options for *"USB Debugging (Security settings)"* to allow simulated input injection.
