# DroidBridge V2 — Virtual Touch Layout Editor

## Architecture

- **Normalized Coordinates:** All touch layouts (`ControlBinding` in `control_profiles` and `ControllerControlMapping` in `controller_mappings`) store normalized `[0.0..1.0]` coordinates.
- **Aspect-Ratio & Letterbox Alignment:** `EmbeddedPhoneScreen.tsx` uses `ResizeObserver` + `computeContainedVideoRect` (`coordinateTransform.ts`) so both interactive touch injection and drag/resize overlay markers align 1:1 with the rendered Android video rectangle across portrait, landscape, window resizing, and Windows DPI scales (`100%–200%`).
- **Controller Studio Integration:** Section 4 (`Touch Layout`) controls `showOverlays`, `overlayOpacity`, and jumps directly to the interactive `EmbeddedPhoneScreen` layout editor in `ControlsView`.
