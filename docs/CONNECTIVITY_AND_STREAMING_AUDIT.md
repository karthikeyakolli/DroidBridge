# DroidBridge — Connectivity & Streaming Root-Cause Audit

**Date**: 2026-11-27  
**Scope**: Full inspection and live diagnostic tracing of DroidBridge V1 across Rust backend (`adb.rs`, `connection_manager.rs`, `wireless_manager.rs`, `mirror_manager.rs`, `input/*`), Android companion (`MainActivity.kt`, `CompanionSessionManager.kt`, `Screens.kt`), Desktop UI (`HomeView.tsx`, `DevicesView.tsx`, `MirrorView.tsx`, `ControlsView.tsx`), and bundled `scrcpy v5.0.1` / `adb 37.0.1` resources.

---

## 1. Executive Summary

Two real technical failures caused poor out-of-the-box reliability:
1. **Fragile Multi-Step Device Connection & Companion Activity Lifecycle Bug**: Connecting required users to manually perform 5 separate technical steps (Install APK, Launch app, dismiss Welcome gate, tap Start Session, forward TCP, copy PINs), while Android screen rotation (`onDestroy` with `isFinishing == false`) left `ServerSocket(38271)` orphaned in memory!
2. **External Window + False `"Streaming"` Detection + Black/Blank Frame Causes**: Mirroring relied on spawning an unintegrated `scrcpy.exe` OS window (`MirrorView.tsx` had no embedded video at all) and declared `MirrorPhase::Streaming` solely from window client bounds (`w > 100 && h > 100`) without verifying incoming packets, decoded frames, or non-black pixel output. Live `PrintWindow` pixel probing showed `scrcpy` can log `INFO: Texture` and report an active `396x881` HWND while outputting `0/121` non-black pixels (100% blank window).

---

## 2. Part A — Device Connection Diagnosis & Root Causes

| Check | Status | Actual Evidence Observed in Code / Live Testing |
| --- | --- | --- |
| Authoritative ADB (`37.0.1-15733141`) | Working | `adb.exe version` = `37.0.1-15733141`, daemon starts cleanly on `tcp:5037`, `adb devices -l` lists authorized emulators reliably. |
| Auto-companion preparation on Connect | **Broken UX / Fails** | `connection_manager.rs::begin_usb_connection` immediately runs `adb forward tcp:38271` and TCP `connect()` without verifying/installing or launching `DroidBridge Mobile`. If companion isn't manually open & listening, connection fails with raw socket timeout/refusal. |
| Android companion launch & rotation lifecycle | **Buggy (`EADDRINUSE` / stale listener)** | `MainActivity.kt` creates `CompanionSessionManager` per Activity instance and only calls `stopSession()` when `isFinishing == true`. Rotating Android (or launching a landscape game) recreates `MainActivity` without closing the old `ServerSocket(38271)`, orphaning the TCP listener and old PIN. Also launching `MainActivity` lands on `WelcomeScreen` with server stopped. |
| Trusted device auto-reconnect & wireless pairing | **Overly complex** | Users see raw ADB serials, two separate Wi-Fi host:port inputs (pairing port + connection port), mDNS jargon, loopback test mode, and two separate 6-digit PINs (Wi-Fi pairing + companion pairing). Previously saved `known_devices` are not auto-reconnected on Home load. |
| Polling overhead | **Slow / noisy** | `adb.rs::list_devices` runs sequential `adb shell pm path` + `adb shell dumpsys package` per device every 4s poll loop. |

---

## 3. Part B — Video Streaming & Blank Screen Diagnosis

### Live Empirical Measurements (`Medium_Phone` AVD, `scrcpy v5.0.1`)

1. **Test 1 — `scrcpy.exe` Verbose Trace (`-V debug`)**:
   - Command: `scrcpy.exe --no-audio --no-control --max-fps 30 --video-bit-rate 4M --max-size 1280`
   - Exact server args captured via ADB shim:
     `app_process / com.genymobile.scrcpy.Server 5.0.1 scid=<hex> log_level=info video_bit_rate=4000000 audio=false max_size=1280 max_fps=30 control=false`
   - Output logged: `INFO: Renderer: direct3d11`, `INFO: Interop: d3d11va`, `INFO: Video decoding: d3d11va`, `INFO: Texture (D3D11VA): 576x1280`.
2. **Test 2 — Win32 `PrintWindow` Pixel Probe Across Renderers**:
   - `D3D11VA` (`CREATE_NO_WINDOW` & normal): `HWND=328438 RECT=396x881 nonBlack=121/121` (renders when GPU D3D11VA interop succeeds and display emits frames).
   - `OpenGL` (`--render-driver=opengl`): Logged `INFO: Texture: 576x1280` and created `HWND=524776 RECT=396x881`, **yet `PrintWindow` sampled `nonBlack=0/121` (100% black blank window)**.
3. **Test 3 — Raw `scrcpy-server v5.0.1` TCP Stream Capture**:
   - Using `tunnel_forward=true` before `app_process` finishes binding `localabstract:scrcpy_<scid>` caused `adb forward` to accept TCP and immediately return EOF (`0` bytes).
   - Using `adb reverse localabstract:scrcpy_<scid> tcp:<port>` AND sending valid `scrcpy v5.0.1` options (**without** rejected `send_codec_meta`) reliably delivered:
     - Bytes `0x00..0x3F` (64 B): Null-padded device name (`sdk_gphone16k_x86_64`)
     - Bytes `0x40..0x4F` (16 B): Video header `[codec_id(4B)="h264" | flags(4B)=0x80000000 | width(4B)=576 | height(4B)=1280]`
     - Bytes `0x50..0x5B` (12 B): Frame header `[pts_and_flags(8B)=0x4000000000000000 | size(4B)=32]` (`CONFIG` packet = H.264 SPS `0x67` + PPS `0x68`)
     - Bytes `0x7C..0x87` (12 B): Frame header `[pts_and_flags(8B)=0x2000000004d7c499 | size(4B)=38047]` (`KEY_FRAME` = H.264 IDR `0x65`)
4. **Test 4 — Bundled FFmpeg Decoder Symbol Check (`dumpbin /EXPORTS`)**:
   - Bundled `resources/scrcpy/avcodec-63.dll` and `avutil-61.dll` export `avcodec_find_decoder`, `avcodec_alloc_context3`, `avcodec_open2`, `avcodec_send_packet`, `avcodec_receive_frame`, `av_packet_alloc`, `av_frame_alloc`, `av_image_copy_to_buffer`, etc.

### Root Causes of the Blank Screen Experience
1. **No Embedded Video in DroidBridge**: `MirrorView.tsx` has zero video surface and delegates display entirely to a separate SDL3 OS process (`scrcpy.exe`).
2. **Window-Geometry False Positive (`MirrorManager::get_status`)**: `mirror_manager.rs` promotes `MirrorPhase::Starting` -> `MirrorPhase::Streaming` whenever `GetClientRect` sees `w > 100 && h > 100` — even when `0` video packets decoded or the swapchain rendered solid black (`0/121` non-black pixels in OpenGL fallback or failed D3D11VA interop).
3. **Silent Static/Asleep Screen & Forward Race**: When `--no-control` launches on a locked/static phone without waking/keyframing, or when `adb forward` races `LocalServerSocket`, zero decoded frames arrive without surfacing clear diagnostics (`No video packets`, `All-black decoded frame`, `Decoder failure`).

---

## 4. Architecture Selection & Corrective Actions

### Selected Rendering Architecture: **Option B — Native Rust `scrcpy v5.0.1` Stream Client + Bundled `avcodec-63.dll` Decoder + WebGL2 YUV420p Canvas inside DroidBridge**
- **Rejected Option C (`SetParent` on `scrcpy.exe`)**: Breaks WebView2 Z-order/overlays, DPI scaling, focus gating, and cannot resolve cross-process SDL3/D3D11 black windows.
- **Chosen Option B**:
  1. Rust connects directly to pinned `scrcpy-server v5.0.1` via `adb reverse` (with automatic `tunnel_forward=true` fallback + dummy-byte wait).
  2. Rust dynamically loads already-bundled `avcodec-63.dll` + `avutil-61.dll` to decode H.264 Annex B packets into planar YUV420p frames inside a single reused buffer, tracking live telemetry:
     - `packets_received`, `frames_decoded`, `non_black_frames`, `last_error`, `stream_width`, `stream_height`, `decoder_name`, and explicit phases (`DiscoveringPhone`, `Connecting`, `StartingScreen`, `ReceivingVideo`, `Streaming`, `Reconnecting`, `Disconnected`, `Failed`).
  3. Rust serves decoded frames over a local authenticated loopback WebSocket (`127.0.0.1:<ephemeral_port>`) cleanly into an embedded **WebGL2 YUV420p shader `<canvas>`** inside DroidBridge's **Play** workspace — giving GPU color conversion, crisp letterboxing, automatic portrait/landscape resizing, exact overlay coordinate alignment, native fullscreen, and low RAM overhead on 4 GB PCs.

### Connection & Companion Corrective Actions
1. **Companion Singleton + Auto-Session Intent (`Android`)**: Hold `CompanionSessionManager` in an Application-scoped singleton (surviving screen rotation!), accept `--ez auto_start true` launch intent so Desktop can connect & open companion in one tap without Welcome-screen blocking, and simplify Android screens (Connect / Session / Basic Help).
2. **One-Click Smart Connect (`Desktop`)**: Clicking **Connect** on any authorized device automatically installs (if missing), launches companion (`auto_start=true`), sets up ADB forwarding, connects, supports one-click reconnect for known devices, and wakes locked/asleep Android displays if needed when starting Play.
3. **Human-First UI & Hidden Advanced Diagnostics**: Move ADB serials, ports, MDNS raw services, video packet/frame counters, decoder state, and copyable logs cleanly into an **Advanced Diagnostics** screen while redesigning **Home**, **Play**, and **Game Controls** around Phone Link / BlueStacks-level simplicity.
