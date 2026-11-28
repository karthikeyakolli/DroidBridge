# DroidBridge V2 — Player Architecture & Multi-Process Evaluation

## 1. Current Architecture (Retained)

DroidBridge uses **two independent Tauri `WebviewWindow`s** inside a single Rust process:
- `"main"` (`index.html#/`): Dashboard, device management, Input Hub, and `PlayerManagerSection`.
- `"player"` (`index.html#/player`): Dedicated gaming display (`PlayerWindow` + `PlayerTopBar` + `PlayerSidebar` + `EmbeddedPhoneScreen`).

Both windows share:
- One `MirrorManager` (`Arc<MirrorManager>`)
- One `scrcpy-server` process per active Android session
- One `FfmpegH264Decoder` (`avcodec-63` / `avutil-61`)
- One `tokio::sync::watch<Option<Arc<Vec<u8>>>>` frame slot
- One `spawn_ws_broadcaster` on `127.0.0.1:{ws_port}` serving concurrent WebSocket clients

## 2. Separate-Process Evaluation (Task F)

| Criterion | Two Tauri `WebviewWindow`s (Current) | Separate OS Player Process |
|---|---|---|
| **Process / Crash Isolation** | WebView2 already isolates renderer processes per window; Rust backend is shared | Full Rust + WebView2 isolation |
| **Frame Sharing** | Existing `watch` channel + localhost WS (`<1 ms` latency, zero extra decoder) | Would require Named Pipes / DXGI shared textures / shared memory |
| **State Synchronization** | Direct `Arc` state + `app.emit_to("player", ...)` / `app.emit_to("main", ...)` | Would require external IPC server & auth |
| **Maintenance Cost** | Low (single binary, single installer, shared SQLite) | High (two binaries, IPC versioning, orphan process cleanup) |
| **Measured 2-WS Performance** | Physical phone `NRROFERSDAIBUWPJ`: 18.40 FPS (2-WS), 28.8 FPS on reopen, 0 WS errors | Speculative; no bottleneck demonstrated |

**Decision:** Retain the existing two-`WebviewWindow` architecture. There is no reproducible defect requiring a separate OS process or Direct3D shared-texture rewrite in Phase 4.

## 3. Blank Window & Stale-Frame Root Causes Addressed

1. **Cached initial frame delivery:** `spawn_ws_broadcaster` immediately sends the latest `watch` frame upon WebSocket handshake completion, preventing blank screens when opening Player mid-stream.
2. **Lifecycle events:** `start_mirroring` and `stop_mirroring` now emit `PLAYER_SESSION_AVAILABLE` and `PLAYER_SESSION_ENDED` to `"player"` when open, so Player connects or shows the idle state immediately.
3. **Letterbox/aspect-ratio sync:** `EmbeddedPhoneScreen` uses `ResizeObserver` + `computeContainedVideoRect` so the WebGL2 canvas and overlay box never stretch past the active video aspect ratio.
