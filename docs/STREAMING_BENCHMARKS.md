# DroidBridge — Standardized Streaming Benchmarks

**Date**: 2026-11-27  
**Desktop Binary**: `droidbridge-desktop.exe` (Tauri 2 + Rust + `avcodec-63` + WebGL2) · Release build  
**Host**: Windows 11 x64 (`10.0.26300`), `31.4 GiB` RAM, Intel Arc 140T (16 GB) GPU  
**Device**: `Medium_Phone` AVD (Android 17 / API 37, `1080×2400` @ `60 Hz`, `sdk_gphone16k_x86_64`)  
**Physical Android Handset & 4 GB PC Tests**: **NOT RUN** (hardware not attached).

---

## 1. Standardized Rust/scrcpy/WebSocket Matrix (`>= 60s` per condition)

Executed via `cargo test --release --lib -j 1 live_standardized_perf_matrix -- --ignored --test-threads=1 --nocapture` with continuous `60 Hz` `ScrcpyControlClient` circular touch motion (`pointer_location = 1` enabled so SurfaceFlinger redraws continuously).

### A. Emulator with Host Hardware GLES (`-gpu host`, `task-1681`, `479.56s`)

| Scenario | Res Target / Out | Cap / Bitrate | Dur | Pkts | Decoded | Non-Black | WS Rx | Avg FPS | Min / Max FPS | Stage A `avg/max` Pkt Gap | Stage B `avg/max` Decode | Stage C `avg/max` WS Send | Errors |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **A1. Balanced Portrait** | `1280` -> `576×1280` | `30` / `4M` | `60s` | `1255` | `1255` | `1255` | `1254` | **`20.92`** | `14` / `26` | `49.1 ms` / `376.3 ms` | `1.66 ms` / `4.13 ms` | `0.25 ms` / `1.28 ms` | `0` |
| **A2. Balanced Landscape** | `1280` -> `1280×576` | `30` / `4M` | `60s` | `1538` | `1538` | `1538` | `1538` | **`25.63`** | `11` / `36` | `40.0 ms` / `591.3 ms` | `1.04 ms` / `3.94 ms` | `0.25 ms` / `2.21 ms` | `0` |
| **B1. Low Resource Portrait** | `720` -> `324×720` | `30` / `2M` | `60s` | `1671` | `1671` | `1671` | `1651` | **`27.85`** | `18` / `36` | `36.9 ms` / `529.2 ms` | `0.65 ms` / `3.70 ms` | `0.20 ms` / `1.58 ms` | `0` |
| **B2. Low Resource Landscape** | `720` -> `720×324` | `30` / `2M` | `60s` | `1642` | `1642` | `1642` | `1640` | **`27.37`** | `23` / `32` | `37.4 ms` / `317.3 ms` | `0.36 ms` / `1.94 ms` | `0.20 ms` / `1.50 ms` | `0` |
| **C1. High Perf Portrait** | `1280` -> `576×1280` | `60` / `8M` | `60s` | `1022` | `1022` | `1022` | `1022` | **`17.03`** | `9` / `23` | `60.0 ms` / `427.2 ms` | `1.96 ms` / `4.29 ms` | `0.26 ms` / `0.60 ms` | `0` |
| **C2. High Perf Landscape** | `1280` -> `1280×576` | `60` / `8M` | `60s` | `1634` | `1634` | `1634` | `1633` | **`27.23`** | `15` / `35` | `37.7 ms` / `505.5 ms` | `1.03 ms` / `3.78 ms` | `0.24 ms` / `2.14 ms` | `0` |
| **D. Active Interaction (Portrait)** | `1280` -> `576×1280` | `30` / `4M` | `60s` | `1017` | `1017` | `1017` | `1017` | **`16.95`** | `7` / `24` | `60.4 ms` / `250.6 ms` | `1.69 ms` / `4.52 ms` | `0.26 ms` / `2.41 ms` | `0` |

Frame interval distributions (`avg / p50 / p95 / max`) in Scenario Group A–D (`-gpu host`):
- `A1 Balanced Portrait`: `49.3 ms` / `46.3 ms` / `99.1 ms` / `378.2 ms` (`1613 kbps`)
- `A2 Balanced Landscape`: `39.1 ms` / `35.3 ms` / `77.3 ms` / `591.2 ms` (`938 kbps`)
- `B1 Low Resource Portrait`: `37.5 ms` / `31.8 ms` / `91.9 ms` / `529.7 ms` (`1009 kbps`)
- `B2 Low Resource Landscape`: `36.9 ms` / `34.2 ms` / `74.8 ms` / `317.4 ms` (`448 kbps`)
- `C1 High Perf Portrait`: `60.2 ms` / `52.6 ms` / `135.0 ms` / `427.4 ms` (`2467 kbps`)
- `C2 High Perf Landscape`: `37.8 ms` / `33.1 ms` / `78.8 ms` / `505.4 ms` (`942 kbps`)
- `D Active Interaction` (60 Hz touch + periodic `KEYCODE_DPAD_UP`/`DOWN`): `60.3 ms` / `56.1 ms` / `114.3 ms` / `250.9 ms` (`1339 kbps`)

#### Scenario E: Stop & Reconnection (`task-1681`, `-gpu host`)
- **Initial Start -> First Frame**: `1,762 ms`
- **Stop Latency (`stop_mirroring`)**: `113 ms`
- **Restart -> First Frame (`reconnect_to_first_frame_ms`)**: **`1,904 ms`**
- **Leftover ADB Tunnels Mid-Stop / Post-Stop**: `adb reverse --list = ""` and `adb forward --list = ""` (`0` stale tunnels)
- **Post-Reconnect Idle Stream Check (`10s`)**: `10` keyframes decoded cleanly, `0` errors.

---

### B. Emulator with Software GLES (`-gpu swiftshader_indirect`, `task-1734`, `138.63s`)

| Scenario | Res | Cap / Bitrate | Dur | Pkts | Decoded | Non-Black | WS Rx | Avg FPS | Min / Max | Stage B `avgDecode` | Stage C `avgWsSend` | `p50` / `p95` Interval |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **A1. Balanced Portrait** | `576×1280` | `30` / `4M` | `60s` | `589` | `589` | `589` | `563` | **`9.82`** | `1` / `29` | `1.57 ms` (`max 3.53 ms`) | `0.28 ms` (`max 1.31 ms`) | `39.6 ms` / `140.6 ms` |
| **A2. Balanced Landscape** | `1280×576` | `30` / `4M` | `60s` | `1267` | `1267` | `1267` | `1193` | **`21.12`** | `17` / `25` | `1.00 ms` (`max 3.99 ms`) | `0.27 ms` (`max 2.10 ms`) | `40.8 ms` / `114.7 ms` |

---

## 2. Live Embedded WebView2 + WebGL2 Application Benchmarks (`>= 60s`)

Executed end-to-end inside `droidbridge-desktop.exe` using WebView2 CDP inspection reading `DiagnosticsView` snapshots (`videoEngine`, `renderer`, `pipelineMetrics`) and Windows process memory/CPU sampling.

| Run | Emulator GPU | Window | Decoded | WS Sent / Coalesced | WebGL2 Rx / Rendered | Stale Frames | Upload / Draw | Live / Peak Notes | Desktop RAM / CPU | WebView2 RAM / CPU |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **`task-1694`** (`Balanced`) | `host` | `60.01s` | `132` | `131` / `1` | `121` / `121` | **`0`** | `0.245` / `0.037 ms` | Settings tap pause | `48.67 MiB` WS (`17.03` Priv) / `0.05%` | `140.94 MiB` WS (`37.97` Priv) / `0.07%` |
| **`task-1720`** (`Balanced`) | `host` | `61.27s` | `381` | `381` / `0` | `368` / `368` | **`0`** | `0.208` / `0.044 ms` | Continuous `input swipe` | `48.75 MiB` WS (`18.80` Priv) / `0.12%` | `138.86 MiB` WS (`37.73` Priv) / `0.07%` |
| **`task-1734`** (`Balanced`) | `swiftshader_indirect` | `61.92s` | `960` | `912` / `48` | `881` / `881` | **`0`** | `0.188` / `0.038 ms` | `fps = 17` (`0` errors) | `48.70 MiB` WS (`17.37` Priv) / `0.22%` | `138.41 MiB` WS (`37.48` Priv) / `0.07%` |

- **1:1 Frame Conservation**: Zero `3×` WebSocket rebuild amplification (`wsFramesSerialized <= framesDecoded`), `0` WebSocket errors, `0` decoder errors, `0` stale WebGL2 frames, `0` black frames.
- **Total Desktop + WebView2 Resource Envelope**: `~187–190 MiB` combined working set (`~55–57 MiB` combined private commit) and `< 0.3%` total host CPU across sustained 60-second runs.
