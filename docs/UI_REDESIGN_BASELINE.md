# DroidBridge V1 — UI Redesign Baseline & Recovery Checkpoint

**Date**: 2026-11-27  
**Baseline Git Recovery Branch**: `checkpoint/pre-liquid-glass-redesign` (created prior to any UI edits)  
**Baseline Reference Benchmarks**: [`docs/STREAMING_BENCHMARKS.md`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/docs/STREAMING_BENCHMARKS.md) · [`docs/FPS_OPTIMIZATION_REPORT.md`](file:///c:/Users/OMEN/.gemini/antigravity/scratch/DroidBridge/docs/FPS_OPTIMIZATION_REPORT.md)  

---

## 1. Pre-Redesign Build & Test Status

| Check | Status | Observed Output |
| --- | --- | --- |
| `npm --prefix apps/desktop run typecheck` (`tsc --noEmit`) | **PASS** | Exit `0` |
| `npm --prefix apps/desktop run build` (`vite build`) | **PASS** | `dist/index.html` (`0.41 kB`), CSS (`11.97 kB`), JS (`326.92 kB`), `2.55s` |
| `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib -j 1` | **PASS** | `33 passed; 0 failed; 5 ignored` (`2.06s`) |
| Windows Production Build (`npm --prefix apps/desktop run tauri build`) | **PASS** | `DroidBridge_0.1.0_x64-setup.exe` (`22,240,514` B) & `DroidBridge_0.1.0_x64_en-US.msi` (`27,316,224` B) |

---

## 2. Pre-Redesign Performance Baseline (Preserved From `docs/STREAMING_BENCHMARKS.md`)

All measurements on `Medium_Phone` AVD (`Android 17` / API 37, `1080×2400`) running on Windows 11 x64 (`31.4 GiB` RAM, Intel Arc 140T). Physical Android device and 4 GB RAM PC tests were **NOT RUN**.

### End-to-End WebView2 + WebGL2 (`Balanced 1280px / 30 FPS / 4M`, `droidbridge-desktop.exe`)

| Metric | SwiftShader (`task-1734`, `61.92s`) | Host GPU (`task-1720`, `61.27s`) |
| --- | --- | --- |
| **Decoded Frames (Stage B)** | `960` | `381` |
| **WS Serialized / Sent (Stage C)** | `912` / `912` (`48` coalesced, `0` err) | `381` / `381` (`0` coalesced, `0` err) |
| **WebGL2 Rendered / Unique Seq (Stage D)** | `881` / `881` (`0` stale) | `368` / `368` (`0` stale) |
| **Stage B Avg Decode Latency** | `1.45 ms` | `1.58 ms` |
| **Stage C Avg WS Send Latency** | `0.33 ms` | `0.29 ms` |
| **Stage D Avg Upload / Draw Time** | `0.188 ms` / `0.038 ms` | `0.208 ms` / `0.044 ms` |
| **Desktop (`droidbridge-desktop.exe`) RAM** | `48.70 MiB` WS (`17.37 MiB` Priv) | `48.75 MiB` WS (`18.80 MiB` Priv) |
| **WebView2 (`msedgewebview2.exe`) RAM** | `138.41 MiB` WS (`37.48 MiB` Priv) | `138.86 MiB` WS (`37.73 MiB` Priv) |
| **Host CPU (`Desktop` + `WebView2`)** | `0.22%` + `0.07%` | `0.12%` + `0.07%` |

### Standardized 60s Streaming Matrix (`live_standardized_perf_matrix`, Host GPU `-gpu host`, `task-1681`)

- **A1 Balanced Portrait (`576×1280`, `30 FPS / 4M`)**: `20.92 FPS` avg (`14..26`), `0` errors
- **A2 Balanced Landscape (`1280×576`, `30 FPS / 4M`)**: `25.63 FPS` avg (`11..36`), `0` errors
- **B1 Low Resource Portrait (`324×720`, `30 FPS / 2M`)**: `27.85 FPS` avg (`18..36`), `0` errors
- **B2 Low Resource Landscape (`720×324`, `30 FPS / 2M`)**: `27.37 FPS` avg (`23..32`), `0` errors
- **C1 High Perf Portrait (`576×1280`, `60 FPS / 8M`)**: `17.03 FPS` avg (`9..23`), `0` errors
- **C2 High Perf Landscape (`1280×576`, `60 FPS / 8M`)**: `27.23 FPS` avg (`15..35`), `0` errors
- **D Active Interaction Portrait (`30 FPS / 4M` + 60 Hz input)**: `16.95 FPS` avg (`7..24`), `0` errors
- **E Reconnection**: Initial `1,762 ms`, Stop `113 ms`, Reconnect-to-first-frame `1,904 ms`, zero stale ADB forwards/reverses.

---

## 3. Captured Pre-Redesign Application Screenshots

Captured live from compiled `droidbridge-desktop.exe` (`1120×740` default window) across all 6 application pages via WebView2 CDP prior to any UI modifications:

- `home.png` — Home view (device-first hero + device list + instructions)
- `play.png` — Play view (embedded WebGL2 stage + right sidebar inspector)
- `controls.png` — Game Controls Studio (profile bar + interactive marker canvas + inspector)
- `devices.png` — Devices view (USB/Wi-Fi devices + Android 11+ pairing + legacy helper)
- `settings.png` — Settings view (ADB/APK/scrcpy overrides, TCP ports, polling controls)
- `diagnostics.png` — Advanced Diagnostics view (ADB/video/input telemetry, engine logs, loopback tester)

---

## 4. Baseline Visual & UX Observations Leading Into Liquid Glass

1. Flat dark slate surfaces (`#0e1116` / `#131820` / `#181f2a`) lack layered translucent hierarchy and depth separation between navigation, content, and transient floating inspectors.
2. No Light theme, System theme sync, or `Reduced Visual Effects` accessibility toggle exists yet (`tauri.conf.json` hardcodes dark background `#0e1116` and `app.css` only defines dark variables).
3. Sidebar cannot collapse cleanly (`224px` → `72px`) and lacks a dedicated `56–64px` top bar across pages.
4. `app.css` previously contained `backdrop-filter: blur(2px)` on `.control-marker.live-overlay` directly over the video `<canvas>` — this must be removed under Rule 2/Rule 9 of the Performance-Preservation Contract.
5. `Play` displays resolution, FPS target, and bitrate as separate dropdowns without quick `Smooth / Balanced / High` presets and without displaying selected target FPS alongside live achieved WebGL2 FPS separately.
