# DroidBridge V2 — Phase 0 Architecture Audit

> **Status:** Read-only audit. No code has been modified.  
> **Date:** 2026-11-28  
> **Git HEAD (at time of audit):** `83f1f24` — docs: add v0.1.1 release notes  
> **Author:** Antigravity architecture audit agent

---

## Table of Contents

1. [Current Architecture Diagram](#1-current-architecture-diagram)
2. [Repository Structure](#2-repository-structure)
3. [Existing Video Pipeline — End-to-End Trace](#3-existing-video-pipeline--end-to-end-trace)
4. [Current Player Implementation](#4-current-player-implementation)
5. [Root Cause: Historical Blank Video](#5-root-cause-historical-blank-video)
6. [Recommended Independent Player Architecture](#6-recommended-independent-player-architecture)
7. [IPC Communication Design](#7-ipc-communication-design)
8. [Video Frame-Sharing Design](#8-video-frame-sharing-design)
9. [Lifecycle and Crash-Recovery Strategy](#9-lifecycle-and-crash-recovery-strategy)
10. [Exact Files Needing Modification](#10-exact-files-needing-modification)
11. [Implementation Sequence](#11-implementation-sequence)
12. [Risks and Regression Testing Strategy](#12-risks-and-regression-testing-strategy)

---

## 1. Current Architecture Diagram

```
┌───────────────────────────────────────────────────────────────────────────┐
│  ANDROID DEVICE                                                            │
│  CompanionSessionManager.kt                                                │
│    TCP server 127.0.0.1 — HELLO / AUTH / PING / SESSION_SYNC protocol     │
└───────────────────┬───────────────────────────────────────────────────────┘
                    │ ADB USB / Wi-Fi + ADB reverse tunnel
                    │
┌───────────────────▼───────────────────────────────────────────────────────┐
│  RUST BACKEND  (single process)                                            │
│                                                                            │
│  connection_manager.rs                                                     │
│    ConnectionState: Idle → Connecting → HelloSent → Connected             │
│    HELLO handshake · port-forward lifecycle · pairing                     │
│                                                                            │
│  mirror_manager.rs  (MirrorManager = Arc<Mutex<MirrorInner>>)             │
│    1. Push scrcpy-server.jar via ADB                                       │
│    2. ADB reverse  localabstract:scrcpy_{scid} → tcp:{stream_port}        │
│    3. Launch scrcpy-server via adb shell app_process (server-only)        │
│    4. TcpListener 127.0.0.1:{stream_port} — accept H.264 stream           │
│    5. Parse 80-byte scrcpy video header (device_name, codec, w, h)        │
│    6. FfmpegH264Decoder (video_decoder.rs)                                │
│         avcodec_send_packet → avcodec_receive_frame                       │
│         Output: DecodedYuvFrame / DBV1 wire format                        │
│    7. tokio::sync::watch channel — single-slot, N subscribers              │
│    8. spawn_ws_broadcaster — TcpListener 127.0.0.1:{ws_port=random}       │
│         RFC 6455 WebSocket · vectored writes · serves multiple clients    │
│                                                                            │
│  input/ (InputCaptureManager, mapping_engine, touch_translator)           │
│    touch events → ADB inject / bridge protocol                            │
│                                                                            │
│  lib.rs — 40+ Tauri IPC commands (invoke_handler)                         │
└───────────────────┬───────────────────────────────────────────────────────┘
                    │ WebSocket  ws://127.0.0.1:{ws_port}
                    │
┌───────────────────▼───────────────────────────────────────────────────────┐
│  WEBVIEW2 FRONTEND  (single Tauri window, 1280×800)                       │
│                                                                            │
│  App.tsx — root state, all IPC calls, tab routing                         │
│  layout/AppShell → GlassSidebar + TopBar                                  │
│                                                                            │
│  MirrorView.tsx                                                            │
│    Floating toolbar · preset selector (Smooth / Balanced / High)          │
│    Wraps EmbeddedPhoneScreen                                               │
│                                                                            │
│  EmbeddedPhoneScreen.tsx                                                   │
│    WebSocket client → receives DBV1 binary frames                         │
│    WebGL2 YUV420p → RGB via BT.601 shader (3 plane textures)              │
│    gl.texSubImage2D (zero-copy from ArrayBuffer slice)                    │
│    gl.drawArrays(TRIANGLE_STRIP, 0, 4)                                    │
│    Direct touch / keyboard / mouse input → Tauri IPC                      │
└───────────────────────────────────────────────────────────────────────────┘
```

**Data flows at a glance:**

| Flow | Transport | Format |
|------|-----------|--------|
| Android H.264 → Rust | ADB TCP reverse tunnel | raw H.264 annexb |
| scrcpy packet → decoder | in-process function call | 12-byte hdr + payload |
| Decoded frame → WS broadcaster | tokio watch channel | `Arc<Vec<u8>>` (DBV1) |
| DBV1 frame → WebView2 | WebSocket binary message | DBV1 (`0x44425631`) |
| Touch/key → Android | Tauri IPC → ADB inject | UTF-8 JSON |
| Session metadata → UI | Tauri event | JSON |

---

## 2. Repository Structure

### Top-level layout

```
DroidBridge/
├── apps/
│   ├── desktop/                   # Tauri 2 + React/TypeScript desktop app
│   └── android/                   # Android companion app (Kotlin)
├── core/
│   ├── bridge-protocol/           # Shared protocol types (Rust + TS)
│   └── shared-types/              # Shared TypeScript types
├── docs/                          # Architecture documents
└── scripts/                       # Build and release scripts
```

### Key source files

| File | Lines | Purpose |
|------|-------|---------|
| `apps/desktop/src-tauri/src/lib.rs` | ~680 | Tauri entry point; all 40+ IPC commands; app bootstrap |
| `apps/desktop/src-tauri/src/mirror_manager.rs` | ~3276 | Complete video pipeline: scrcpy push/launch, TCP accept, FFmpeg decode, WS broadcast |
| `apps/desktop/src-tauri/src/video_decoder.rs` | ~661 | `FfmpegH264Decoder` (Windows DLL loading); `DecodedYuvFrame`; DBV1 wire format |
| `apps/desktop/src-tauri/src/connection_manager.rs` | ~893 | `ConnectionState` FSM; HELLO handshake; ADB port-forward lifecycle |
| `apps/desktop/src-tauri/src/models.rs` | ~334 | All shared Rust data types: `MirrorSessionInfo`, `MirrorConfig`, `MirrorPhase`, `DesktopSettings`, `PipelineMetrics` |
| `apps/desktop/src-tauri/src/adb.rs` | — | ADB command runner (wrapper around `adb` binary) |
| `apps/desktop/src-tauri/src/wireless_manager.rs` | — | Wi-Fi / mDNS pairing and reconnect |
| `apps/desktop/src-tauri/src/bridge_client.rs` | — | TCP BridgeClient connecting to companion TCP server |
| `apps/desktop/src-tauri/src/input/` | — | `capture_manager`, `config_store`, `mapping_engine`, `touch_translator` |
| `apps/desktop/src-tauri/Cargo.toml` | — | Deps: Tauri 2, tokio, rusqlite, uuid, windows-sys 0.61 |
| `apps/desktop/src-tauri/tauri.conf.json` | — | Single window (1280×800); bundled resources: `resources/scrcpy/*`, `resources/android/droidbridge-mobile.apk` |
| `apps/desktop/src/App.tsx` | — | Root React component; all state; IPC calls; tab routing |
| `apps/desktop/src/components/EmbeddedPhoneScreen.tsx` | ~641 | WebGL2 YUV420p renderer; WebSocket client; touch/keyboard/mouse input |
| `apps/desktop/src/components/MirrorView.tsx` | — | Play tab wrapper; floating toolbar; preset selector |
| `apps/desktop/src/components/ControlsView.tsx` | — | Game Controls Studio |
| `apps/desktop/src/components/HomeView.tsx` | — | Home / welcome screen |
| `apps/desktop/src/components/DevicesView.tsx` | — | Device list and connection workflow |
| `apps/desktop/src/components/SettingsView.tsx` | — | App settings |
| `apps/desktop/src/components/DiagnosticsView.tsx` | — | FPS telemetry and diagnostics panel |
| `apps/desktop/src/components/layout/` | — | `AppShell.tsx`, `GlassSidebar.tsx`, `TopBar.tsx` |
| `apps/desktop/src/styles/` | — | `tokens.css`, `app.css` — design tokens and global styles |
| `apps/android/app/src/main/java/com/droidbridge/mobile/session/CompanionSessionManager.kt` | ~559 | TCP server on 127.0.0.1; HELLO/AUTH/PING/SESSION_SYNC protocol |
| `apps/android/app/src/main/java/com/droidbridge/mobile/protocol/BridgeProtocol.kt` | — | Protocol message types |
| `apps/android/app/src/main/java/com/droidbridge/mobile/telemetry/DeviceTelemetryProvider.kt` | — | Device metrics |
| `core/bridge-protocol/rust/src/lib.rs` | — | Protocol types (Rust) |
| `core/bridge-protocol/src/index.ts` | — | Protocol types (TypeScript) |
| `core/shared-types/src/index.ts` | — | Shared TypeScript types |

---

## 3. Existing Video Pipeline — End-to-End Trace

Each stage cites the actual source location verified during this audit.

```
Stage 1  SCRCPY SERVER PUSH
  mirror_manager.rs:596-614
  adb push  <bundle>/scrcpy-server  /data/local/tmp/droidbridge-scrcpy-video.jar

Stage 2  ADB REVERSE TUNNEL
  mirror_manager.rs:638-655
  adb reverse  localabstract:scrcpy_{scid_hex}  tcp:{stream_port}
  stream_port = random ephemeral, chosen by OS (TcpListener on :0)

Stage 3  SCRCPY SERVER LAUNCH (server-only, no viewer)
  mirror_manager.rs:657-707
  adb -s {serial} shell CLASSPATH=/data/local/tmp/droidbridge-scrcpy-video.jar \
      app_process / com.genymobile.scrcpy.Server 2.5 \
      scid={hex} video_bit_rate={bps} audio=false control=false cleanup=false
  Note: scrcpy.exe is NOT launched. No SDL2/SDL3 viewer. Server-only.

Stage 4  TCP STREAM ACCEPT
  mirror_manager.rs:618-632, 950-973
  TcpListener on 127.0.0.1:{stream_port}
  stream_listener.accept() with 9-second timeout
  Accepted stream = raw H.264 annexb from Android encoder

Stage 5  SCRCPY VIDEO HEADER PARSE
  video_decoder.rs:39-58  parse_scrcpy_video_header()
  80-byte header:
    device_name[64] | codec_id[4] | flags[4] | initial_width[4] | initial_height[4]

Stage 6  FFMPEG DECODER INIT
  video_decoder.rs:302-414  FfmpegH264Decoder::new()
  LoadLibraryW("avutil-61.dll")   — from scrcpy bundle dir (SetDllDirectoryW first)
  LoadLibraryW("avcodec-63.dll")
  avcodec_find_decoder(AV_CODEC_ID_H264)
  avcodec_alloc_context3 + avcodec_open2
  Flags: AV_CODEC_FLAG_LOW_DELAY | AV_CODEC_FLAG2_FAST

Stage 7  PACKET LOOP
  mirror_manager.rs:1044-1307  spawn_embedded_stream_worker (inner loop)
  Each packet:
    12-byte header: pts[8] | flags[4] | size[4] (implicit from rest of message)
    flags & 0x01 = config packet (SPS/PPS) → prepend to next IDR, do not decode alone
    flags & 0x80000000 = resize event → decoder.flush() + dimension update
  Config + IDR combined → send as single AVPacket

Stage 8  FFMPEG DECODE
  video_decoder.rs:423-582  FfmpegH264Decoder::decode_packet()
  avcodec_send_packet(ctx, pkt)
  avcodec_receive_frame(ctx, frame)
  Output frame: AV_PIX_FMT_YUV420P
  Assembled into DecodedYuvFrame:
    DBV1 wire format:
      magic(4=0x44425631) | width(4) | height(4) | seq(8) | Y(w*h) | U(w/2*h/2) | V(w/2*h/2)
  Stored as: DecodedYuvFrame { width, height, non_black, packet_bytes: Arc<Vec<u8>> }

Stage 9  WATCH CHANNEL DISPATCH
  mirror_manager.rs:1222
  frame_tx.send(Some(frame.packet_bytes))
  tokio::sync::watch::channel — single-slot, always holds latest frame
  Multiple rx clones supported → perfect for multi-window delivery

Stage 10  WEBSOCKET BROADCASTER
  mirror_manager.rs:787-908  spawn_ws_broadcaster()
  TcpListener on 127.0.0.1:0 (random ephemeral port = ws_port)
  Accepts multiple concurrent WebSocket clients (RFC 6455 handshake)
  For each client: clones frame_rx, sends current frame immediately on connect
  Streams subsequent frames via tokio::sync::watch changed() notification
  Vectored I/O (write_vectored) for WS frame headers + payload

Stage 11  WEBSOCKET CLIENT (WEBVIEW2)
  EmbeddedPhoneScreen.tsx:251
  new WebSocket(`ws://127.0.0.1:${wsPort}`)
  Triggered when: mirror.wsPort !== null && isStreamActive
  onmessage → ArrayBuffer → parse DBV1 header → extract Y/U/V planes

Stage 12  WEBGL2 RENDER
  EmbeddedPhoneScreen.tsx:134-407
  Fragment shader: BT.601 YCbCr → RGB conversion
  3 textures: texY (w×h, R8), texU (w/2×h/2, R8), texV (w/2×h/2, R8)
  gl.texSubImage2D for each plane update (zero-copy slice of received ArrayBuffer)
  gl.drawArrays(TRIANGLE_STRIP, 0, 4) — full-screen quad
  Canvas element: <canvas class="embedded-video-canvas">
```

### Performance characteristics (measured, Portrait 576×1280)

| Metric | Value |
|--------|-------|
| Average decoded FPS | ~9.7 FPS (emulator, SwiftShader GLES) |
| Target FPS | 30 FPS |
| Stream interruptions | 0 |
| Black frames | 0 |
| WS errors | 0 |

Emulator FPS is limited by SwiftShader software rendering on the Android side. Physical device results will differ.

---

## 4. Current Player Implementation

### What exists today

The current "player" is **not a separate window**. It is a React subtree inside the single Tauri WebView2 window:

| Component | File | Role |
|-----------|------|------|
| `MirrorView` | `components/MirrorView.tsx` | Outer wrapper; floating toolbar; preset selector (Smooth/Balanced/High); wraps `EmbeddedPhoneScreen` |
| `EmbeddedPhoneScreen` | `components/EmbeddedPhoneScreen.tsx` | WebSocket client + WebGL2 canvas renderer + touch/key/mouse input |

### What is missing for V2

| Feature | Current state |
|---------|---------------|
| Independent OS window | ❌ — single Tauri window only |
| Actual OS fullscreen | ❌ — `toggle_mirror_fullscreen` IPC sets a boolean; no `window.set_fullscreen()` call |
| Independent window lifecycle | ❌ — closing main window closes everything |
| Window focus for keyboard input | ✅ — works within single window; needs re-verification with second window |
| Maximize / minimize | ❌ — not wired for the player separately |
| `focus_mirror_window` IPC | ⚠️ — stub; only checks if streaming is active, does not focus an OS window |

### Stubs to remove / replace in V2

```rust
// lib.rs:279  focus_mirror_window — currently a stub
#[tauri::command]
async fn focus_mirror_window(state: State<'_, AppState>) -> Result<bool, String> {
    // TODO: actually focus the player WebviewWindow
}

// lib.rs:284  toggle_mirror_fullscreen — boolean toggle only
#[tauri::command]
async fn toggle_mirror_fullscreen(state: State<'_, AppState>) -> Result<(), String> {
    // TODO: call player_window.set_fullscreen(true)
}
```

---

## 5. Root Cause: Historical Blank Video

### What was tried before

`mirror_manager.rs:123-162` still contains `build_scrcpy_args()`, a function that constructs arguments for launching `scrcpy.exe` as a standalone GUI viewer (`--no-control --no-audio`). This code is **no longer called** but was the original design.

### Why it caused blank video

```
scrcpy.exe (SDL3 viewer)
  │
  ├── SDL3_CreateWindow → requests HWND
  ├── SDL3_GPU_CreateDevice → D3D11CreateDevice → owns DXGI device
  └── presents frames to DXGI swap chain on its HWND

WebView2 (Chromium compositor)
  │
  ├── Compositor owns its own D3D11 device
  └── Renders into its own DXGI swap chain

Result: SDL3 and WebView2 each create a separate D3D11 device.
        SDL3 window gets HWND → renders there (outside WebView2).
        SDL3 never renders into the WebView2 canvas.
        WebView2 canvas shows nothing (white/black).
        SDL3 window itself may appear blank if it doesn't receive
        the video connection (depends on timing race with our TCP listener).
```

### The fix (implemented in V1)

Replace the full `scrcpy.exe` viewer with:
1. **scrcpy-server only** — `adb shell app_process` runs the server component on the Android side
2. **In-process FFmpeg decode** — Rust reads the H.264 stream directly, decodes with avcodec
3. **WebSocket broadcast** — DBV1 frames delivered to WebView2 over local WS
4. **WebGL2 render** — EmbeddedPhoneScreen renders YUV planes on a `<canvas>` inside WebView2

This keeps everything within WebView2's compositor. No SDL3, no separate HWND, no D3D11 conflict.

> ⚠️ **For V2:** Any second Tauri `WebviewWindow` must render video through its own WebGL2 canvas connected to the **same ws_port WebSocket**. Do NOT reintroduce scrcpy.exe or SDL3. Do NOT attempt Direct3D texture sharing between processes.

---

## 6. Recommended Independent Player Architecture

### Decision: Second Tauri WebviewWindow (Option A — Recommended)

**Rationale:**

| Criterion | Option A: Second WebviewWindow | Option B: Separate Process |
|-----------|-------------------------------|---------------------------|
| Rust changes required | ~10 lines (open/close commands) | Major (IPC, shared mem, DLL re-init) |
| Video pipeline changes | None | Requires Named Pipe or shared memory |
| Tauri state sharing | ✅ Arc shared across all windows | ❌ Requires new IPC layer |
| FFmpeg DLL re-init | ✅ Not needed | ❌ DLLs must load again in new process |
| Player-to-main IPC | ✅ Same Tauri invoke_handler | ❌ Requires OS IPC channel |
| Input routing | ✅ Existing Tauri commands | ❌ Must re-route through main process |
| Memory overhead | WebView2 instance (~100–150 MB) | Entire new process (~300–500 MB) |
| Implementation risk | Low | High |

### How it works

```
MAIN WINDOW (1280×800)
  Tauri label: "main"
  URL: index.html#/ (existing app)
  Owns: ConnectionManager, MirrorManager, all Tauri state
  Has: "Pop Out Player" button in MirrorView toolbar

                    ┌──────────────────────────┐
                    │  Tauri AppState (Arc<_>)  │
                    │  shared across all windows│
                    └───────────┬──────────────┘
                                │
  open_player_window() IPC ─────┤
                                ▼
PLAYER WINDOW (variable size, default 540×1140)
  Tauri label: "player"
  URL: index.html#/player (new hash route)
  Minimal chrome: title bar + close/maximize/fullscreen buttons
  Contains: PlayerWindow.tsx → <EmbeddedPhoneScreen wsPort={from IPC} />
  Input: keyboard/mouse captured here, routed via existing Tauri IPC
  WS: connects own WebSocket to ws://127.0.0.1:{same ws_port}
```

### ws_port delivery to player window

The player window calls `get_mirror_status` (existing IPC, already returns `ws_port`) when it mounts. It then opens its own WebSocket connection. No new data pipe needed.

```typescript
// PlayerWindow.tsx  (new component)
useEffect(() => {
  invoke<MirrorSessionInfo>('get_mirror_status').then(info => {
    if (info.ws_port) setWsPort(info.ws_port);
  });
}, []);
```

### Multiple WebSocket clients

The existing `spawn_ws_broadcaster` already handles concurrent WS clients via a `loop { listener.accept() }` pattern. Each accepted client gets its own clone of `frame_rx`. Both windows receive the same frames at the same time with zero additional Rust code.

---

## 7. IPC Communication Design

### New commands to add (lib.rs)

```rust
/// Open (or focus) the independent player window.
/// Returns the current ws_port so the player can connect immediately.
#[tauri::command]
async fn open_player_window(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<u16>, String>;

/// Close the player window gracefully (does not stop the stream).
#[tauri::command]
async fn close_player_window(app: AppHandle) -> Result<(), String>;

/// Return whether the player window is currently open.
#[tauri::command]
async fn get_player_window_state(app: AppHandle) -> Result<bool, String>;
```

### Existing commands reused by player window unchanged

| Command | Used by player for |
|---------|-------------------|
| `get_mirror_status` | Retrieve `ws_port` on mount |
| `inject_direct_touch` | Forward touch events |
| `dispatch_input_event` | Forward keyboard/mouse events |
| `release_all_inputs` | Release on window blur |
| `stop_mirroring` | Stop button in player chrome |
| `get_pipeline_metrics` | FPS overlay in player |

### Events emitted to all windows

Tauri's `app.emit()` already broadcasts to all windows. `mirror_status_changed` and `pipeline_metrics` events will reach the player window without modification.

---

## 8. Video Frame-Sharing Design

### Current frame channel

```rust
// mirror_manager.rs — existing code, unchanged for V2
let (frame_tx, frame_rx) = tokio::sync::watch::channel::<Option<Arc<Vec<u8>>>>(None);
```

**Properties:**
- **Single-slot**: always holds the most recent frame
- **Multi-subscriber**: each `frame_rx.clone()` gets its own cursor; all subscribers see every frame
- **Zero-copy delivery**: `Arc<Vec<u8>>` — no allocation per subscriber; reference-counted

### V2 frame delivery

```
frame_tx (MirrorManager)
    │
    ├─► frame_rx clone 1 → spawn_ws_broadcaster client 1 → MAIN WINDOW WS
    └─► frame_rx clone 2 → spawn_ws_broadcaster client 2 → PLAYER WINDOW WS
```

Both WebSocket clients are served by the **same broadcaster task** via its `loop { listener.accept() }`. No new Rust code needed in the frame path.

### Why Named Pipes / shared memory are not needed

At 30 FPS, 1280×576 YUV420p, each DBV1 frame is approximately:

```
w*h + 2*(w/2*h/2) + 20-byte header
= 1280*576 + 2*640*288 + 20
= 737,280 + 368,640 + 20
≈ 1.1 MB per frame
30 FPS × 1.1 MB = 33 MB/s
```

Localhost WebSocket throughput on modern Windows is well above 1 GB/s. The WS path adds negligible latency (<1 ms). Named pipes offer no meaningful advantage at this bandwidth.

> **Future option:** If sub-millisecond frame latency becomes a requirement (e.g., 120 FPS physical device), replace the WS broadcaster with a Windows Named Pipe to the player process and use a `BITMAPINFO`-compatible shared memory section. This is not needed for the current 30 FPS target.

---

## 9. Lifecycle and Crash-Recovery Strategy

### State machine

```
STREAMING SESSION ACTIVE  (MirrorManager.phase = Streaming)
       │
       ├── User opens player window
       │       open_player_window() IPC
       │       WebviewWindowBuilder::new(app, "player", ...)
       │       Player mounts → get_mirror_status → ws_port
       │       Player opens WebSocket to ws://127.0.0.1:{ws_port}
       │       Player renders video
       │
       ├── User closes player window
       │       Window destroy event
       │       Player WS disconnects
       │       MirrorManager.phase stays Streaming ← PRESERVED
       │       Main window unaffected
       │
       ├── User reopens player window
       │       Same as "opens player window" above
       │       ws_port is still valid → WS reconnects immediately
       │
       ├── User stops stream from main window
       │       stop_mirroring IPC
       │       MirrorManager drops frame_tx → broadcaster task ends
       │       ws_port becomes None in MirrorSessionInfo
       │       Player receives WS close → shows "Stream stopped" placeholder
       │       Player stays open but idle
       │
       ├── Main application crashes
       │       stop_blocking_on_exit() in lib.rs runs synchronous cleanup:
       │         ADB reverse removed, scrcpy-server killed
       │       Player window closes as part of process exit (all windows die)
       │
       └── Player application crashes (window panic / renderer crash)
               MirrorManager continues (separate Rust task, unaffected)
               ws_port still valid
               User can reopen player window → auto-reconnects
```

### Recovery invariants

| Event | MirrorManager | ws_port | Player window |
|-------|---------------|---------|---------------|
| Player closed by user | Streaming ✅ | Valid ✅ | Gone |
| Player WS drops | Streaming ✅ | Valid ✅ | Reconnects on reopen |
| Stream stopped | Idle | None | Shows placeholder |
| Main window crash | Cleaned up | N/A | Closes with process |
| scrcpy-server killed externally | Reconnect flow required | None | Shows error |

---

## 10. Exact Files Needing Modification

### Rust backend

| File | Change |
|------|--------|
| `apps/desktop/src-tauri/src/lib.rs` | Add `open_player_window`, `close_player_window`, `get_player_window_state` commands; register in `invoke_handler!`; fix `focus_mirror_window` stub to call `app.get_webview_window("player").unwrap().set_focus()`; fix `toggle_mirror_fullscreen` to call `window.set_fullscreen(true)` |
| `apps/desktop/src-tauri/tauri.conf.json` | No change required — player window created dynamically via `WebviewWindowBuilder` |

### React / TypeScript frontend

| File | Change |
|------|--------|
| `apps/desktop/src/App.tsx` | Add `#/player` hash route handler; add `open_player_window` IPC call in MirrorView toolbar; listen for `mirror.wsPort` changes to pass to player |
| `apps/desktop/src/components/MirrorView.tsx` | Add "Pop Out" button to floating toolbar; call `open_player_window` IPC |

### New files to create

| File | Purpose |
|------|---------|
| `apps/desktop/src/components/PlayerWindow.tsx` | Standalone player React component: full-window `EmbeddedPhoneScreen`, minimal chrome (close / maximize / fullscreen / stop buttons), FPS overlay, "stream stopped" placeholder |
| `apps/desktop/src/views/PlayerApp.tsx` *(optional)* | Root for `#/player` route if App.tsx routing grows complex |

### Vite config

`apps/desktop/vite.config.ts` — No change required if using hash routing (`#/player`). The same `index.html` entry point is used. Vite's SPA mode handles hash routes. Only needed if the player requires a completely separate HTML bundle (MPA config) — not recommended for V2.

---

## 11. Implementation Sequence

### Phase 1A — Rust: open/close player window (est. 1–2 hours)

```rust
// lib.rs — add these two commands

#[tauri::command]
async fn open_player_window(app: AppHandle, state: State<'_, AppState>) -> Result<Option<u16>, String> {
    // 1. If player window already exists, focus it and return ws_port
    if let Some(w) = app.get_webview_window("player") {
        let _ = w.set_focus();
        let mm = state.mirror_manager.lock().await;
        return Ok(mm.get_ws_port());
    }
    // 2. Create new player window
    let _ = tauri::WebviewWindowBuilder::new(
        &app,
        "player",
        tauri::WebviewUrl::App("index.html#/player".into()),
    )
    .title("DroidBridge Player")
    .inner_size(540.0, 1140.0)
    .min_inner_size(320.0, 480.0)
    .decorations(true)
    .build()
    .map_err(|e| e.to_string())?;
    // 3. Return current ws_port
    let mm = state.mirror_manager.lock().await;
    Ok(mm.get_ws_port())
}

#[tauri::command]
async fn close_player_window(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("player") {
        w.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}
```

Register in `invoke_handler!` macro in `lib.rs`.

### Phase 1B — React: PlayerWindow component (est. 2–3 hours)

```typescript
// apps/desktop/src/components/PlayerWindow.tsx
// Minimal chrome: close / fullscreen / stop buttons + EmbeddedPhoneScreen
// Calls get_mirror_status on mount to get ws_port
// Listens for mirror_status_changed event to update ws_port dynamically
// Shows "Stream stopped — return to DroidBridge" placeholder when ws_port is null
```

### Phase 1C — React: hash route (est. 30 min)

Add `#/player` route in `App.tsx` or root router that renders `<PlayerWindow />` when path matches.

### Phase 1D — React: Pop Out button (est. 30 min)

Add a "Pop Out" icon button to `MirrorView.tsx` floating toolbar. On click: `invoke('open_player_window')`.

### Phase 1E — Integration test

1. Connect device → start streaming → verify main window shows video.
2. Click "Pop Out" → player window opens → verify player window shows same video stream.
3. Close player window → verify main window still streams.
4. Click "Pop Out" again → verify player reconnects to same stream.
5. Stop streaming from main window → verify player shows "stopped" placeholder.
6. Restart streaming → verify both windows show video.

### Phase 1F — Input test (est. 1 hour)

1. Click inside player canvas → verify touch events reach Android.
2. Type in player window → verify keyboard events reach Android.
3. Verify that keyboard focus in player does not interfere with main window.
4. Verify `release_all_inputs` fires when player window loses focus.

### Phase 1G — Fullscreen and resize (est. 1 hour)

1. Wire fullscreen button in player chrome → `app.get_webview_window("player").set_fullscreen(true)`.
2. Verify WebGL2 canvas resizes with player window (EmbeddedPhoneScreen ResizeObserver already handles this).
3. Test orientation change while player is open.

---

## 12. Risks and Regression Testing Strategy

### Identified risks

| Risk | Severity | Mitigation |
|------|----------|-----------|
| Second WebView2 instance memory | Medium | Minimize player HTML; no sidebar, no unused components. Expected overhead: ~100–150 MB |
| Keyboard focus split | Medium | Each window handles its own input; `release_all_inputs` on blur — test carefully |
| `ws_port` delivery race (player opens before ws_port set) | Low | Player polls `get_mirror_status` with 500 ms retry; watch `mirror_status_changed` event |
| `backdrop-filter` on player canvas | Low | PlayerWindow.tsx must NOT apply backdrop-filter to or above the `<canvas>` |
| Continuous animations competing with video | Low | No CSS animations in PlayerWindow; video render loop is the only animation |
| scrcpy-server killed if player window closes and main thinks session ended | None | Player close does NOT call stop_mirroring; only explicit stop button does |
| DLL loading conflict (second avcodec load) | None | Player uses the same WS stream — no second FFmpeg decode; DLLs loaded once in Rust |

### Regression test suite

#### Rust unit tests (existing — run unchanged after any lib.rs edit)

```powershell
cd apps/desktop/src-tauri
cargo test -- --test-threads=1
```

Expected: All 33 existing tests pass.

#### Streaming regression

```
1. start_mirroring → verify ws_port set
2. Open WebSocket to ws_port → receive ≥1 DBV1 frame within 2s
3. Open SECOND WebSocket to same ws_port → both clients receive frames
4. Close first WS → second WS continues receiving frames
5. Measure FPS over 60s via second WS — must be ≥ baseline (not degraded by player)
```

#### Connection regression

```
1. list_devices → ADB device appears
2. smart_connect_device → ConnectionState = Connected
3. start_mirroring → MirrorPhase = Streaming, ws_port set
4. open_player_window → player window opens, displays video
5. stop_mirroring → MirrorPhase = Idle, ws_port = null
6. Player shows placeholder
7. start_mirroring again → player auto-reconnects
```

#### Do NOT break

- ADB connectivity (USB and Wi-Fi pairing)
- scrcpy pipeline (push → launch → stream accept)
- FPS telemetry (`get_pipeline_metrics`, `PipelineMetrics`)
- Smooth / Balanced / High streaming presets
- Control profiles (Game Controls Studio)
- Settings persistence (rusqlite)
- Liquid Glass UI in main window
- Performance contract: no `backdrop-filter` above video canvas

---

## Appendix A — Existing IPC Command Inventory

All 40+ commands registered in `lib.rs` as of audit date.

**Connection / Device:**
`check_environment`, `list_devices`, `install_companion`, `launch_companion`, `begin_usb_connection`, `smart_connect_device`, `begin_direct_connection`, `submit_pairing_code`, `refresh_device_status`, `ping_companion`, `disconnect_session`, `get_session_state`, `get_settings`, `update_settings`

**Mirror / Streaming:**
`check_mirror_environment`, `get_mirror_status`, `start_mirroring`, `stop_mirroring`, `focus_mirror_window` *(stub)*, `toggle_mirror_fullscreen` *(stub)*

**Controls / Input:**
`list_control_profiles`, `create_control_profile`, `save_control_profile`, `delete_control_profile`, `rename_control_profile`, `duplicate_control_profile`, `restore_default_control_profile`, `select_control_profile`, `export_control_profile`, `import_control_profile`, `get_control_status`, `start_control_session`, `stop_control_session`, `set_control_mode`, `dispatch_input_event`, `release_all_inputs`, `inject_direct_touch`

**Wireless:**
`auto_connect_known_wireless`, `get_wireless_state`, `set_selected_transport`, `discover_wireless_mdns`, `pair_wireless_device`, `connect_wireless_device`, `bootstrap_legacy_wireless`, `disconnect_wireless_device`, `reconnect_wireless_device`, `list_known_devices`, `forget_known_device`, `get_startup_notice`

**New commands to add in V2 Phase 1:**
`open_player_window`, `close_player_window`, `get_player_window_state`

---

## Appendix B — DBV1 Wire Format

```
Offset  Size   Field
0       4      Magic: 0x44425631 ("DBV1")
4       4      Width (u32 little-endian)
8       4      Height (u32 little-endian)
12      8      Sequence number (u64 little-endian)
20      w*h    Y plane (luma)
20+w*h  w/2*h/2  U plane (Cb chroma)
20+w*h+w/2*h/2  w/2*h/2  V plane (Cr chroma)
```

Total frame size for 1280×576: `20 + 737,280 + 184,320 + 184,320 = 1,105,940 bytes ≈ 1.05 MB`

---

## Appendix C — Key Rust Types

```rust
// models.rs
pub struct MirrorSessionInfo {
    pub session_id: String,
    pub device_serial: String,
    pub phase: MirrorPhase,
    pub ws_port: Option<u16>,        // ← player uses this
    pub stream_width: Option<u32>,
    pub stream_height: Option<u32>,
    pub config: MirrorConfig,
}

pub enum MirrorPhase {
    Idle,
    Starting,
    Streaming,
    Stopping,
    Error(String),
}

pub struct PipelineMetrics {
    pub decoded_frames: u64,
    pub black_frames: u64,
    pub decoder_errors: u64,
    pub ws_errors: u64,
    pub current_fps: f64,
    pub avg_fps: f64,
    pub session_duration_secs: f64,
}
```

---

*End of DroidBridge V2 Phase 0 Architecture Audit*
