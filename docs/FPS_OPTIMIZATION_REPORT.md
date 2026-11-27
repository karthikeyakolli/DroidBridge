# DroidBridge — Real-Time Streaming FPS Optimization Report

**Date**: 2026-11-27  
**Baseline Reference**: [`docs/FPS_BASELINE_REPORT.md`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/docs/FPS_BASELINE_REPORT.md)  
**Benchmark Details**: [`docs/STREAMING_BENCHMARKS.md`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/docs/STREAMING_BENCHMARKS.md)  
**Environment**: HP OMEN Slim Gaming Laptop 16-an0xxx · Windows 11 x64 (`10.0.26300`) · `31.4 GiB` RAM · Intel Arc 140T (16 GB) GPU · `Medium_Phone` AVD (Android 17, API 37, `1080×2400` @ `60 Hz`)  
**Unverified Scope**: Physical Android hardware and 4 GB RAM Windows PC were not available and are marked **NOT RUN**.

---

## 1. Root Causes Identified

1. **Primary Ceiling on Android Emulator (`~85–90%` of baseline `5–12 FPS` limit)**:  
   Source-isolation runs ([`docs/FPS_BASELINE_REPORT.md`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/docs/FPS_BASELINE_REPORT.md)) holding the desktop binary constant while switching only the AVD graphics backend from `-gpu swiftshader_indirect` to `-gpu host` increased `High-60` Stage A packet arrival from **`5.35 FPS` -> `42.10 FPS`** (`max = 50 FPS`, `7.9×`), proving the desktop decoder + WebSocket + WebGL2 stages (`~2.5 ms/frame` total) were not the `5–12 FPS` cap.
2. **`3×` Redundant WebSocket & WebGL2 Rebuilds (`EmbeddedPhoneScreen.tsx`)**:  
   The WebGL2/WebSocket `useEffect` depended on `[mirror.wsPort, mirror.phase]`. Each session startup transitions `"starting" -> "receiving_video" -> "streaming"`, tearing down the WebSocket, deleting GL textures/shaders, and reconnecting twice per stream (`wsFramesSerialized = 325` for `109` decoded frames in `task-1524`, transmitting `342.8 MiB` for `~115 MiB` of unique video and producing `staleFrames = 1`).
3. **Per-Frame `~1.1 MiB` Buffer Clone & DLL Reloads (`video_decoder.rs`)**:  
   `FfmpegH264Decoder::decode_packet` zero-filled a reusable `~1.1 MiB` (`576×1280` YUV420p + `20 B` header) buffer and cloned it on every decoded frame (`Vec::clone()`), and reloaded `avutil-61.dll`/`avcodec-63.dll` on dynamic resolution or repeated config headers.
4. **Per-Frame `~1.1 MiB` WebSocket Frame Allocation & Copy (`mirror_manager.rs`)**:  
   `encode_ws_binary_frame(&frame_bytes)` allocated a fresh `~1.1 MiB` `Vec<u8>` and copied the entire YUV payload on every frame transmitted to the WebView2 canvas.
5. **Hot-Path Lock Contention & Per-Frame Sorting (`mirror_manager.rs`)**:  
   `spawn_embedded_stream_worker` acquired `tokio::sync::Mutex` (`MirrorInner`) multiple times per packet/frame and allocated + sorted a 240-element `Vec<u64>` inside the receive/decode loop on every decoded frame instead of aggregating stats on UI status polling.

---

## 2. Targeted Code Optimizations Applied

| Stage | File | Optimization Applied |
| --- | --- | --- |
| **Stage D (WebGL2)** | [EmbeddedPhoneScreen.tsx](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src/components/EmbeddedPhoneScreen.tsx) | Replaced `mirror.phase` dependency in the WebGL2/WebSocket `useEffect` with boolean `isStreamActive` (`[mirror.wsPort, isStreamActive]`) so shaders, textures, and WebSocket connect **once per stream**. |
| **Stage B (Decoder)** | [video_decoder.rs](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src-tauri/src/video_decoder.rs) | Changed `DecodedYuvFrame.packet_bytes` to `Arc<Vec<u8>>`, writing `DBV1` header and Y/U/V planes directly into the final buffer without zero-init or `.clone()`. Configured `+low_delay` / `+fast` via `av_opt_set` (`avutil-61.dll`) and added `avcodec_flush_buffers` (`flush()`) for resolution/config resets without reloading DLLs. |
| **Stage C (WebSocket)** | [video_decoder.rs](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src-tauri/src/video_decoder.rs), [mirror_manager.rs](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src-tauri/src/mirror_manager.rs) | Added `build_ws_binary_header` + `write_ws_binary_vectored` using `IoSlice` (`[header, &payload]`) over `AsyncWriteExt::write_vectored`, eliminating per-frame `~1.1 MiB` WS buffer allocation and copy. |
| **Stage A / B / E (Stats)** | [mirror_manager.rs](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/apps/desktop/src-tauri/src/mirror_manager.rs) | Replaced per-packet `MirrorInner` `tokio::sync::Mutex` locks and per-frame interval sorting with lock-free `PipelineRuntimeStats` atomics (`apply_to_session` computes intervals only on `get_status()` / failure); `MirrorInner` is locked only on phase/dimension transitions. |

---

## 3. Before vs. After Comparison (All Measured Results)

### A. Pipeline Overhead & Live WebView2 WebGL2 (`Balanced 1280px / 30 FPS / 4M`, `Medium_Phone` SwiftShader)

| Metric | Before (`task-1524`, `31.06s`) | After (`task-1734`, `61.92s`) | Change |
| --- | --- | --- | --- |
| **Decoded Frames (Stage B)** | `109` | `960` | Sustained `61.9s` |
| **WS Frames Serialized / Decoded Ratio** | `325 / 109` (**`2.98×`**) | `912 / 960` (**`0.95×`**, `48` coalesced, `0` rebuilds) | **Eliminated `3×` rebuild storm** |
| **Stale WebGL2 Frames (`staleFrames`)** | `1` | **`0`** | **`0` stale frames** |
| **Live WebGL2 Instant FPS Sample** | `13 FPS` (`3 FPS` in earlier diagnostic sample) | **`17 FPS`** (`881 / 881` unique seq rendered) | Higher steady throughput |
| **Stage D GPU Upload / Draw Time** | `0.190 ms` / `0.041 ms` | `0.188 ms` / `0.038 ms` (`0.226 ms` total) | Sub-millisecond render |
| **Desktop (`droidbridge-desktop.exe`) RAM** | `49.95 MiB` WS (`18.31 MiB` Priv) | **`48.70 MiB`** WS (`17.37 MiB` Priv) | `-1.25 MiB` WS (`-0.94 MiB` Priv) |
| **WebView2 (`msedgewebview2.exe`) RAM** | `132.91 MiB` WS (`37.74 MiB` Priv) | `138.41 MiB` WS (`37.48 MiB` Priv) | Stable (`~187 MiB` combined WS) |
| **Desktop + WebView2 CPU (% of machine)** | `0.13%` + `0.06%` | `0.22%` + `0.07%` | `< 0.3%` total host CPU |

### B. Sustained `60s` Streaming FPS — Before vs. After

| Mode / GPU Backend | Before (`docs/FPS_BASELINE_REPORT.md`) | After (`60s` Standardized Matrix) |
| --- | --- | --- |
| **SwiftShader `Balanced` Portrait (`576×1280`)** | `1.37 FPS` (`task-1495`, `62s`, scroll stop) / `4.45 FPS` (`task-1563`, `20s`) / `9.71 FPS` (`task-1315`) | **`9.82 FPS`** (`max = 29`, `p50 = 39.59 ms`, `task-1734`) |
| **SwiftShader `Balanced` Landscape (`1280×576`)** | `1.18 FPS` (`task-1495`, `62s`, scroll stop) / `11.98 FPS` (`task-1315`) | **`21.12 FPS`** (`min = 17`, `max = 25`, `task-1734`) |
| **Host GPU `Balanced` Portrait (`576×1280`)** | `13.00 FPS` (`task-1571`, `20s` vertical swipe) | **`20.92 FPS`** (`min = 14`, `max = 26`, `task-1681`) |
| **Host GPU `Balanced` Landscape (`1280×576`)** | — | **`25.63 FPS`** (`min = 11`, `max = 36`, `task-1681`) |
| **Host GPU `Low Resource` (`324×720` / `720×324`)** | — | **`27.85 FPS` Portrait** (`max 36`) / **`27.37 FPS` Landscape** (`max 32`) |
| **Host GPU `High Perf` Landscape (`1280×576 @ 60`)** | `42.10 FPS` (`task-1571`, `20s`, Settings scroll) | **`27.23 FPS`** (`max 35`, full-screen circular sweep `task-1681`; portrait software H.264 encoder saturated at `2467 kbps` / `17.03 FPS`) |

---

## 4. Assessment Against Targets

- **Desktop Pipeline Headroom**: Across all `60s` post-optimization runs, Stage B FFmpeg decode averaged **`0.36–1.96 ms`**, Stage C vectored WebSocket send averaged **`0.20–0.33 ms`**, and Stage D WebGL2 texture upload + draw averaged **`0.23–0.32 ms`**. Combined desktop pipeline processing is **`~0.8–2.6 ms/frame`** (~`380–1,200 FPS` theoretical desktop budget) with **`0` decoder errors**, **`0` WS errors**, and **`0` stale WebGL2 frames**.
- **Target `30 FPS` Attainment**:
  - In `Low resource` (`720px @ 30 FPS / 2M`) on `-gpu host`, DroidBridge already sustains **`27.4–27.9 FPS`** average (`max 36`).
  - In `Balanced` (`1280px`) and `High` (`60 FPS`), the remaining ceiling is **Android emulator frame generation & CPU software H.264 encoding** (`c2.android.avc.encoder`), where emulator Portrait frame encoding at `1280px` caps around `17–21 FPS` (while `Landscape` hits `25.6–27.2 FPS` and isolated Settings motion hits `42.10 FPS` up to `50 FPS`).
  - Real-device `30 FPS` / `60 FPS` hardware-encoder (`MediaCodec`) validation requires a physical Android device and remains **NOT RUN**.
