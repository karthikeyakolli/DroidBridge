# DroidBridge — Troubleshooting Guide

## 1. Phone Not Appearing in Home or Devices

- **Symptom**: Phone is plugged in or on Wi-Fi, but DroidBridge shows zero ready phones.
- **Checks**:
  1. Confirm **Developer Options** and **USB Debugging** are turned on in Android Settings.
  2. Switch Android's USB mode from *Charging only* to *File Transfer (MTP)* if prompted.
  3. Try a direct motherboard/laptop USB port and a data-capable cable (charge-only cables never carry data).
  4. On Windows, check Device Manager for missing Google/OEM ADB USB drivers.

## 2. "Permission Needed" / `unauthorized` Phone

- **Symptom**: DroidBridge shows **Permission Needed** next to your phone.
- **Resolution**:
  1. Unlock the phone screen and tap **Allow** on *"Allow USB debugging?"* (check *Always allow from this computer*).
  2. If no popup appears, open **Developer Options -> Revoke USB debugging authorizations**, reconnect, and accept the prompt.

## 3. Companion Install Fails (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`)

- **Symptom**: Auto-install or APK install fails because an older developer/debug build with a different key is still installed.
- **Resolution**:
  1. Uninstall **DroidBridge Mobile** from the phone (or run `adb uninstall com.droidbridge.mobile`).
  2. Click **Connect Phone** in DroidBridge Desktop **Home** to auto-install the release APK cleanly.

## 4. "Waiting for Phone Companion" / Connection Refused

- **Symptom**: `Connect Phone` could not reach the companion on the phone.
- **Checks**:
  1. Ensure the phone screen is unlocked so DroidBridge can launch **DroidBridge Mobile** automatically (`auto_start`).
  2. If battery optimization or background restrictions stopped the app, open **DroidBridge Mobile** on the phone — it binds automatically on startup (`Connect` tab).
  3. Open **Advanced Diagnostics** in the bottom-left sidebar to check `ADB`, `Companion Session`, and `Last Error`, or copy the diagnostics JSON.

## 5. Wi-Fi Pairing Cannot Find or Connect to Phone

- **Symptom**: Automatic discovery finds no phone, or Wi-Fi connect fails.
- **Checks**:
  1. Confirm Windows and the Android phone are on the same Wi-Fi network (guest networks / AP isolation block peer-to-peer Wi-Fi debugging).
  2. In Android **Settings -> Developer Options -> Wireless Debugging**, note that the **pairing code + port** (inside *Pair device with pairing code*) is different from the **main Wireless Debugging port**.
  3. Enter the IP address and port manually in **Devices -> Pair Phone over Wi-Fi** if automatic discovery is blocked by your router.

## 6. Black or Frozen Embedded Screen in **Play**

- **Symptom**: Video stream fails to show real frames or shows `all_black_frames` / `no_video_packets`.
- **Checks**:
  1. Unlock the phone screen — secure lock screens and protected DRM/banking apps block frame capture with black frames by design.
  2. Try lowering Quality from **High** (`1080p / 60 FPS`) to **Balanced** (`720p / 30 FPS`) in **Play**.
  3. Open **Advanced Diagnostics** to verify `Packets`, `Frames Decoded`, `Non-Black Frames`, and `WebGL2 Renderer` telemetry.

## 7. Game Controls Not Responding or Stuck Keys

- **Checks**:
  1. In **Play**, make sure the control mode toggle is set to **Play Mode** (not *Edit Mode*) and click inside the embedded phone screen so it has keyboard focus.
  2. Click **Release All** (or click outside the embedded screen) to release any stuck keys immediately.
  3. On Xiaomi/Redmi/POCO/Oppo/Vivo phones, enable *"USB Debugging (Security settings)"* in Android Developer Options so Android permits touch injection.
