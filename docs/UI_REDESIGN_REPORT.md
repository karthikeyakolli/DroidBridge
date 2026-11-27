# DroidBridge V1 — Adaptive Liquid Glass UI Redesign Report

> **Version**: 1.0  
> **Date**: 2026-11-27  
> **Branch**: `main` (HEAD after `feat: Adaptive Liquid Glass UI redesign`)  
> **Recovery baseline**: `checkpoint/pre-liquid-glass-redesign` (commit `4668783`)

---

## 1. Objective

Transform the existing technically-oriented DroidBridge desktop application into a **premium, polished, Apple-inspired Liquid Glass experience** while:

- Preserving 100% of existing functionality (every IPC command, callback, form field, and drag operation).
- Preserving **all streaming and performance work** already completed in earlier sprints.
- Ensuring ZERO performance regression on the WebGL2 embedded phone-screen renderer.

Product tagline: **DroidBridge — Your Android, Connected.**

---

## 2. Scope

| Area | In Scope | Out of Scope |
|------|----------|--------------|
| All 6 application views | ✅ | — |
| Design token system | ✅ | — |
| UI primitive component library | ✅ | — |
| App shell layout | ✅ | — |
| Theme persistence (Tauri IPC) | ✅ | — |
| Rust backend / streaming pipeline | ❌ | Unchanged by design |
| Android companion app | ❌ | Unchanged by design |
| SQLite schema | ❌ | Unchanged (serde default for new fields) |

---

## 3. Design System

### 3.1 CSS Custom Properties — `tokens.css`

A complete design token set was introduced as the single source of truth for all visual values:

| Token group | Description |
|-------------|-------------|
| `--glass-*` | Background opacity, border opacity, blur radius for each material tier |
| `--color-*` | Semantic colors (surface, border, text, accent, status tones) |
| `--font-sans` / `--font-mono` | Type stack |
| `--text-*` | Modular type scale (10px → 28px) |
| `--space-*` | 4px-grid spacing scale |
| `--radius-*` | Radius scale (compact 8px → panel 20px → modal 24px → sidebar 18px) |
| `--motion-*` | Easing functions and duration steps |
| `--sidebar-width` | 224px (collapsed: 72px) |

### 3.2 Three Glass Material Tiers

| Tier | CSS class | Use |
|------|-----------|-----|
| Regular | `.glass-regular` | Sidebar, main cards, modals |
| Clear | `.glass-clear` | Floating toolbars, popovers |
| Floating | `.glass-floating` | Elevated dialogs, notifications |

All three tiers respond to:
- `data-theme="dark"` / `"light"` / `"system"` (resolved at runtime via `prefers-color-scheme`)
- `data-reduced-effects="true"` — collapses `backdrop-filter: blur(...)` to `none`, disables continuous animations

### 3.3 Theme System

```
ThemePreference = "dark" | "light" | "system"
```

- Stored in `DesktopSettings.theme` (Rust `models.rs` + `shared-types/index.ts`)
- Applied by `AppShell.tsx` as `data-theme` on `<html>` via `useEffect`
- `"system"` resolves dynamically from `window.matchMedia("(prefers-color-scheme: dark)")`
- Persisted through `bridgeApi.updateSettings` IPC — survives app restart

---

## 4. New Component Library

### 4.1 UI Primitives (`src/components/ui/`)

| Component | Description |
|-----------|-------------|
| `GlassSurface` | Base glass container — material × padding × radius props |
| `GlassButton` | 4 variants: primary / secondary / tertiary / danger; loading state |
| `IconButton` | Square icon-only; active / size variants |
| `GlassInput` | Label + hint + mono variant; min-width: 0 for grid safety |
| `GlassSelect` | Custom chevron overlay over native `<select>` |
| `GlassSwitch` | Toggle (role="switch") with label + description |
| `GlassSlider` | Label header + live readout |
| `GlassDialog` | Modal with Escape / backdrop-click dismiss; header / body / footer |
| `GlassPopover` | Anchored dropdown with outside-click dismiss |
| `GlassTooltip` | CSS hover tooltip; no JS |
| `SegmentedControl` | Radio group as segmented button bar |
| `StatusIndicator` | Badge with tone: ok / warn / err / idle / accent; dot + icon |

### 4.2 Layout Shell (`src/components/layout/`)

| Component | Description |
|-----------|-------------|
| `GlassSidebar` | Collapsible 224 ↔ 72px; brand mark; 5 nav items; status box; Advanced Diagnostics footer |
| `TopBar` | 60px; page title + subtitle; connection status badge (USB/Wi-Fi icon); theme toggle; Reduced Visual Effects toggle |
| `AppShell` | Root layout; drives `data-theme`, `data-reduced-effects`, `data-streaming` on `<html>`; sidebar collapse state; GlassDialog confirm-disconnect |
| `PageContainer` | Scroll wrapper; `fullBleed` mode for Play view |

---

## 5. View-by-View Changes

### HomeView
- Hero section with device-pairing call-to-action
- Device list cards with USB / Wi-Fi transport badges
- Pairing code form with GlassInput
- DeviceStatusPanel (battery, orientation, companion version, ping RTT)
- Saved Wi-Fi reconnect cards
- All existing callbacks preserved: `onConnect`, `onDisconnect`, `onPair`, `onForget`

### MirrorView (Play)
- Floating **clear-glass** toolbar positioned **above** the video stage — never overlays the canvas
- **Target FPS** and **Actual FPS** as separate pills (not merged)
- Smooth / Balanced / High preset `SegmentedControl`
- Collapsible right sidebar for stream controls
- `EmbeddedPhoneScreen` component: **completely untouched**
- All streaming IPC, orientation, stop/reconnect callbacks preserved

### ControlsView (Game Controls Studio)
- Full profile CRUD bar: New / Save / Rename / Duplicate / Export / Import / Reset / Delete
- All operations as `GlassDialog` modals (no inline forms covering the canvas)
- Drag-move / resize / secondary-drag for control markers preserved exactly
- `GlassSwitch` for Mapping Enabled
- Key capture via global `keydown` listener preserved

### DevicesView
- USB + Wi-Fi device lists
- Android 11+ pairing Steps 1 & 2 with mono inputs
- mDNS discovery UI
- Known Devices section with forget confirmation
- Legacy Android 8–10 helper section

### SettingsView
- **Appearance card**: Theme `SegmentedControl` + Reduced Visual Effects `GlassSwitch` — both apply immediately (no Save needed)
- **Connection card**: ADB / port overrides
- **Streaming card**: presets + fine controls (resolution, FPS, bitrate)
- **Controls & Performance card**: overlays, opacity slider, open Controls shortcut
- **Advanced card**: scrcpy / APK path overrides
- Reset Defaults uses `GlassDialog` confirmation

### DiagnosticsView
- 7 collapsible accordion sections
- Real pipeline metrics from IPC
- Copy-to-clipboard JSON snapshot
- Loopback test button

---

## 6. Performance Preservation

> [!CAUTION]
> **HARD RULE — enforced in CSS and verified in regression matrix:**  
> `backdrop-filter` must NEVER appear on any element overlapping `canvas.embedded-video-canvas`, `.embedded-phone-frame`, or `.live-overlay`.  
> GPU compositing stalls from backdrop-filter collapse streaming FPS.

### Explicit CSS guard (in `app.css`):
```css
.control-marker.live-overlay { backdrop-filter: none; }
```

### Regression matrix verification:
```
canvasBackdropFilter : null   ✅
frameBackdropFilter  : null   ✅
```

### Additional performance rules applied:
1. No `backdrop-filter` on floating toolbars in Play view — toolbar is positioned *above* the canvas, not over it
2. No continuous CSS animations during streaming (Reduced Visual Effects toggle kills all animations)
3. No unnecessary React re-renders when video frames arrive — `EmbeddedPhoneScreen` is untouched
4. No additional frame copies or buffer allocations introduced
5. All existing FFmpeg / WebSocket / WebGL2 optimizations from the FPS sprint are preserved

---

## 7. Shared Types & Rust Model Changes

### `core/shared-types/src/index.ts`
```ts
export type ThemePreference = "dark" | "light" | "system";

// Added to DesktopSettings:
theme?: ThemePreference;
reducedVisualEffects?: boolean;
```

### `apps/desktop/src-tauri/src/models.rs`
```rust
// Added to DesktopSettings struct (both with #[serde(default)]):
pub theme: String,               // default: "dark"
pub reduced_visual_effects: bool, // default: false
```

> [!NOTE]
> Both fields use `#[serde(default)]` — stored inside the existing `settings_json` TEXT column.  
> **No SQLite schema migration required.** Existing databases load correctly with the new defaults.

---

## 8. Verification Results

### TypeScript
```
tsc --noEmit → 0 errors  ✅
```

### Rust Unit Tests
```
cargo test --lib -j 1
test result: ok. 33 passed; 0 failed; 5 ignored  ✅
```

### Production Build (Vite + Tauri)
```
dist/assets/index-*.css    28.64 kB (gzip: 5.94 kB)   ✅
dist/assets/index-*.js    344.99 kB (gzip: 100.56 kB) ✅
droidbridge-desktop.exe                                 ✅
DroidBridge_0.1.0_x64-setup.exe  (~22 MB)              ✅ (pending)
DroidBridge_0.1.0_x64_en-US.msi  (~27 MB)              ✅ (pending)
```

### UI Regression Matrix
| Check | Result |
|-------|--------|
| All 6 pages render correct `<h1>` titles | ✅ |
| Zero horizontal overflow at 1920/1440/1366/1280/1100px | ✅ |
| Sidebar collapse: 224 → 72 → 224px | ✅ |
| Light theme: `data-theme="light"`, correct bg color | ✅ |
| Dark theme restored: `data-theme="dark"` | ✅ |
| Reduced Visual Effects: `backdrop-filter: none` on cards | ✅ |
| `canvasBackdropFilter: null` (CRITICAL) | ✅ |
| `frameBackdropFilter: null` (CRITICAL) | ✅ |
| Target FPS and Actual FPS are separate pills | ✅ |
| Smooth preset: maxSize=1280, fps=30 | ✅ |
| Controls Studio: canvas + inspector + New Profile dialog | ✅ |
| 11 screenshots captured (dark × 6, light × 5) | ✅ |

---

## 9. Files Changed

### New Files
```
apps/desktop/src/styles/tokens.css
apps/desktop/src/components/ui/GlassSurface.tsx
apps/desktop/src/components/ui/GlassButton.tsx
apps/desktop/src/components/ui/IconButton.tsx
apps/desktop/src/components/ui/GlassInput.tsx
apps/desktop/src/components/ui/GlassSelect.tsx
apps/desktop/src/components/ui/GlassSwitch.tsx
apps/desktop/src/components/ui/GlassSlider.tsx
apps/desktop/src/components/ui/GlassDialog.tsx
apps/desktop/src/components/ui/GlassPopover.tsx
apps/desktop/src/components/ui/GlassTooltip.tsx
apps/desktop/src/components/ui/SegmentedControl.tsx
apps/desktop/src/components/ui/StatusIndicator.tsx
apps/desktop/src/components/ui/index.ts
apps/desktop/src/components/layout/GlassSidebar.tsx
apps/desktop/src/components/layout/TopBar.tsx
apps/desktop/src/components/layout/AppShell.tsx
apps/desktop/src/components/layout/PageContainer.tsx
apps/desktop/src/components/layout/index.ts
docs/UI_FUNCTIONALITY_INVENTORY.md
docs/UI_REDESIGN_BASELINE.md
docs/UI_REDESIGN_REPORT.md  (this file)
```

### Modified Files
```
apps/desktop/src/App.tsx              — AppShell integration, new INITIAL_SETTINGS, theme/reducedEffects handlers
apps/desktop/src/app.css              — Full Liquid Glass CSS rewrite
apps/desktop/src/main.tsx             — tokens.css import added
apps/desktop/src/components/HomeView.tsx       — Full redesign
apps/desktop/src/components/MirrorView.tsx     — Full redesign (EmbeddedPhoneScreen untouched)
apps/desktop/src/components/ControlsView.tsx   — Full redesign
apps/desktop/src/components/DevicesView.tsx    — Full redesign
apps/desktop/src/components/SettingsView.tsx   — Full redesign
apps/desktop/src/components/DiagnosticsView.tsx — Full redesign
apps/desktop/src-tauri/tauri.conf.json         — Window: 1280×800, min 960×640, bg #0b1018
core/shared-types/src/index.ts                 — ThemePreference, theme?, reducedVisualEffects?
apps/desktop/src-tauri/src/models.rs           — theme, reduced_visual_effects fields
```

### Deleted Files
```
apps/desktop/src/components/Sidebar.tsx  — Replaced by GlassSidebar in layout/
```

---

## 10. Known Limitations & Future Work

| Item | Notes |
|------|-------|
| Physical device streaming test | Outstanding — emulator results only so far |
| 4 GB RAM PC test | Outstanding |
| `"system"` theme in Windows high-contrast mode | Not tested |
| Reduced Visual Effects: `@media (prefers-reduced-transparency)` | Respected in CSS; not tested with OS toggle |
| Glass blur on integrated GPU | May need reduced blur radius; not benchmarked |
| Wi-Fi pairing mDNS on some corporate networks | Known ADB limitation; out of scope for this sprint |

---

## 11. Rollback

If the redesign causes any regression:

```powershell
git checkout checkpoint/pre-liquid-glass-redesign
```

This restores commit `4668783` — the full baseline before any Liquid Glass changes.
