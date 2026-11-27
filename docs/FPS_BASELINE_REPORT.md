# DroidBridge — Real-Time Streaming FPS Baseline Report

**Date**: 2026-11-27  
**Host Environment**: HP OMEN Slim Gaming Laptop 16-an0xxx · Windows 11 x64 (`10.0.26300`) · `31.4 GiB` RAM · Intel Arc 140T (16 GB) GPU  
**Target Android Device**: `Medium_Phone` AVD (Android 17 emulator, API 37, `1080×2400` @ `60.00 Hz` SurfaceFlinger, `sdk_gphone16k_x86_64`)  
**Physical Android Handset / 4 GB PC**: None available (marked explicitly as **NOT RUN**).

---

## 1. Pre-Optimization Baseline Check Summary

| Suite / Command | Outcome | Observed Result |
| --- | --- | --- |
| `core/shared-types` (`npm run typecheck`) | **PASS** | Exit `0` |
| `apps/desktop` (`npm run build`) | **PASS** | `tsc --noEmit && vite build` clean (`326.94 kB` JS, `11.97 kB` CSS) |
| `apps/desktop/src-tauri` (`cargo test --lib -j 1`) | **PASS** | `33 passed; 0 failed; 3 ignored` (`2.07s`) |
| `live_adb_scrcpy_control_delivery_multitouch_and_cleanup` (`--test-threads=1`) | **PASS** | `1080×2400` multi-touch + keycode injection + clean teardown |
| `live_adb_streaming_orientation_fullscreen_and_disconnect` (`--test-threads=1`) | **PASS** | `576×1280` -> `1280×576` (`POST-ROTATE 4s: 108 pkts, 106 dec`) -> `324×720` |

---

## 2. Sustained Baseline Streaming Results (`62s` Portrait + `62s` Landscape)

### A. Uncontended Discrete-Swipe Baseline (`task-1495`, Debug build, `Medium_Phone -gpu swiftshader_indirect`, `Balanced 1280/30/4M`)

| Metric | Portrait (`62s`) | Landscape (`62s`) | Combined (`124s`) |
| --- | --- | --- | --- |
| **Source / Output Resolution** | `1080×2400` -> `576×1280` | `2400×1080` -> `1280×576` | Dynamic switch |
| **Configured Cap / Bitrate** | `30 FPS` / `4M` | `30 FPS` / `4M` | `30 FPS` / `4M` |
| **Incoming Packets (Stage A)** | `85` | `74` | `164` (`397,831` B) |
| **Decoded Frames (Stage B)** | `85` | `73` | `162` |
| **WebSocket Frames Delivered (Stage C)** | `87` | `71` | `160` (`176.95 MB` YUV) |
| **Average FPS** | `1.37` | `1.18` | `1.31` |
| **Min / Max 1s FPS** | `0` / `10` | `0` / `16` | `0` / `16` |
| **Frame Interval (`p50` / `p95` / `max`)** | `102.8 ms` / `457.8 ms` / `21.20 s` | — | `100.2 ms` / `510.7 ms` / `29.02 s` |
| **Stage B Decode Latency (`avg` / `max`)** | `6.33 ms` / `10.84 ms` | — | `6.61 ms` / `13.62 ms` |
| **Stage C WS Send Latency (`avg` / `max`)** | `0.33 ms` / `0.52 ms` | — | `0.33 ms` / `0.65 ms` |
| **Black Frames / Decoder Errors / Coalesced** | `0` / `0` / `0` | `0` / `0` / `2` | `0` / `0` / `2` |
| **Orientation Transition Time** | — | `391.2 ms` (`reset = 0.37 ms`) | `391.2 ms` |

*(For comparison, earlier `task-1315` debug run where `Settings` stayed mid-list rather than stopping at scroll bounds recorded **Portrait `9.71 FPS` (`602` frames, `min=2`, `max=18`)** and **Landscape `11.98 FPS` (`743` frames, `min=6`, `max=19`)** with `0` black frames and `0` interruptions.)*

---

## 3. Baseline Embedded WebView2 + WebGL2 Benchmark (`task-1524`, Release Build, `31.06s`, SwiftShader)

Measured inside running `droidbridge-desktop.exe` (`Balanced 1280px / 30 FPS / 4M`, Portrait `576×1280`):

- **Stage A (Reception)**: `110` packets, `206,706` B, `46` kbps, `avg_packet_interval = 315.0 ms` (`max = 22.54 s`, `42` delays > 100ms).
- **Stage B (FFmpeg `avcodec-63` Release)**: `109` submitted, `109` decoded, `0` errors, **`avgDecodeUs = 1,316 µs` (`1.32 ms`)**, `maxDecodeUs = 4,040 µs`.
- **Stage C (WebSocket Broadcaster)**: **`wsFramesSerialized = 325`**, `wsFramesSent = 325`, `wsBytesSent = 359,433,750` B (~`342.8 MiB`), `avgWsSendUs = 350 µs` (`0.35 ms`), `maxWsSendUs = 670 µs`, `wsErrors = 0`.
  - **Finding**: `wsFramesSerialized` (`325`) was **~3× `framesDecoded` (`109`)** because `EmbeddedPhoneScreen.tsx`'s `useEffect` depended on `mirror.phase` and closed/reopened the WebSocket across `starting -> receiving_video -> streaming`, triggering duplicate WS client sends!
- **Stage D (WebGL2 Canvas)**: `wsConnected = true`, `wsFramesReceived = 98`, **`uniqueSeqRendered = 97`**, **`staleFrames = 1`**, live **`fps = 13`**, **`avgUploadMs = 0.19 ms`**, **`avgDrawMs = 0.041 ms`**, `avgFrameGapMs = 116.09 ms`, `maxFrameGapMs = 478.90 ms`, `renderError = null`.
- **Host Footprint**:
  - `droidbridge-desktop.exe`: `49.95 MiB` WS (`18.31 MiB` Priv), `0.13%` CPU
  - `msedgewebview2.exe`: `132.91 MiB` WS (`37.74 MiB` Priv), `0.06%` CPU

---

## 4. Source-Bottleneck Isolation Matrix (`task-1563` vs `task-1571`, Identical Release Binary, Continuous 60 Hz Touch Scroll)

| Emulator GPU Backend | Preset | Duration | Packets / Decoded | Average FPS | Min / Max FPS | Stage A `avgPacketInterval` | Stage B `avgDecode` | Stage C `avgWsSend` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `swiftshader_indirect` (CPU GLES) | `Balanced-30` | `20s` | `89` / `89` | **`4.45`** | `1` / `8` | `245.9 ms` | `1.35 ms` | `0.32 ms` |
| `swiftshader_indirect` (CPU GLES) | `High-60` | `20s` | `107` / `107` | **`5.35`** | `0` / `10` | `192.1 ms` | `1.39 ms` | `0.29 ms` |
| `host` (Intel Arc 140T GLES) | `Balanced-30` | `20s` | `260` / `260` | **`13.00`** | `2` / `44` | `80.6 ms` | `1.80 ms` | `0.25 ms` |
| `host` (Intel Arc 140T GLES) | `High-60` | `20s` | `842` / `842` | **`42.10`** | `31` / `50` | `25.2 ms` (`p50=21.5 ms`) | `1.98 ms` | `0.24 ms` |

### Root-Cause Diagnosis

1. **Emulator SwiftShader Bottleneck (~85–90% of `5–12 FPS` Cap)**: When switching only `-gpu swiftshader_indirect` -> `-gpu host` on the same host and binary, `High-60` Stage A packet delivery jumped **`7.9×`** (`5.35 FPS` -> `42.10 FPS`, `max 50 FPS`). Desktop stages B (`1.3–2.0 ms`), C (`0.24–0.35 ms`), and D (`0.23 ms`) total **`~2.5 ms/frame`** (>350 FPS theoretical desktop pipeline ceiling).
2. **SurfaceFlinger Idle Gating**: `scrcpy-server` is display-damage driven; static UI pauses (such as list scroll bounds) emit `0` frames, pulling long idle windows down (`max_packet_interval = 21–29s`).
3. **Identified Desktop Optimization Targets**:
   - Eliminate `3×` redundant WebSocket/WebGL2 teardown & shader rebuild across `starting -> receiving_video -> streaming` in `EmbeddedPhoneScreen.tsx`.
   - Eliminate `1.1 MiB` per-frame `Vec::clone()` in `video_decoder.rs` (`Arc<Vec<u8>>` / zero-clone handoff) and configure `av_opt_set(ctx, "flags", "low_delay", 0)` via documented FFmpeg `avutil-61.dll`.
   - Eliminate `1.1 MiB` per-frame WS `Vec<u8>` allocation & `memcpy` in `spawn_ws_broadcaster` (`encode_ws_binary_frame`) by using vectored `write_vectored` (`IoSlice` header + frame slice) and immediate `rx` drop cleanup.
   - Remove per-packet `MirrorInner` mutex locks (`3–4` acquisitions per packet) and per-frame `Vec` allocation/sort on the decode hot path by moving counters to lock-free atomics.
   - Throttle/isolate WebGL2 React telemetry so `App.tsx` does not re-render top-level app state during active play.
