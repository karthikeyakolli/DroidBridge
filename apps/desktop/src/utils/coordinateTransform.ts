export interface Rect2D {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface NormalizedPoint {
  normX: number;
  normY: number;
}

/**
 * Computes the exact `object-fit: contain` content rectangle inside a container
 * of size `containerWidth x containerHeight` for a video of size
 * `videoWidth x videoHeight` (all in CSS pixels).
 */
export function computeContainedVideoRect(
  containerWidth: number,
  containerHeight: number,
  videoWidth: number,
  videoHeight: number,
): Rect2D {
  if (
    !Number.isFinite(containerWidth) ||
    !Number.isFinite(containerHeight) ||
    containerWidth <= 0 ||
    containerHeight <= 0
  ) {
    return { left: 0, top: 0, width: 0, height: 0 };
  }
  if (
    !Number.isFinite(videoWidth) ||
    !Number.isFinite(videoHeight) ||
    videoWidth <= 0 ||
    videoHeight <= 0
  ) {
    return { left: 0, top: 0, width: containerWidth, height: containerHeight };
  }

  const containerAspect = containerWidth / containerHeight;
  const videoAspect = videoWidth / videoHeight;

  if (containerAspect > videoAspect) {
    // Pillarboxed (container is wider than video)
    const height = containerHeight;
    const width = height * videoAspect;
    return {
      left: (containerWidth - width) / 2,
      top: 0,
      width,
      height,
    };
  }

  // Letterboxed (container is taller/narrower than video)
  const width = containerWidth;
  const height = width / videoAspect;
  return {
    left: 0,
    top: (containerHeight - height) / 2,
    width,
    height,
  };
}

/**
 * Converts a pointer event's `(clientX, clientY)` (CSS pixels, already
 * DPI-scaled by WebView2) into normalized `[0, 1]` coordinates relative to the
 * actual rendered Android video rectangle inside `boxRect`.
 */
export function clientPointToNormalized(
  clientX: number,
  clientY: number,
  boxRect: Rect2D,
  videoWidth: number,
  videoHeight: number,
): NormalizedPoint | null {
  if (
    !Number.isFinite(clientX) ||
    !Number.isFinite(clientY) ||
    boxRect.width <= 0 ||
    boxRect.height <= 0
  ) {
    return null;
  }

  const content = computeContainedVideoRect(
    boxRect.width,
    boxRect.height,
    videoWidth,
    videoHeight,
  );
  if (content.width <= 0 || content.height <= 0) {
    return null;
  }

  const localX = clientX - (boxRect.left + content.left);
  const localY = clientY - (boxRect.top + content.top);
  const normX = Math.min(1, Math.max(0, localX / content.width));
  const normY = Math.min(1, Math.max(0, localY / content.height));
  return { normX, normY };
}

/**
 * Applies relative pointer-lock movement deltas (`movementX`, `movementY`) to
 * a normalized `[0, 1]` cursor position.
 */
export function applyPointerLockDelta(
  curNormX: number,
  curNormY: number,
  movementX: number,
  movementY: number,
  contentWidth: number,
  contentHeight: number,
  sensitivity = 1.0,
): NormalizedPoint {
  if (contentWidth <= 0 || contentHeight <= 0) {
    return { normX: curNormX, normY: curNormY };
  }
  const dx = (movementX * sensitivity) / contentWidth;
  const dy = (movementY * sensitivity) / contentHeight;
  return {
    normX: Math.min(1, Math.max(0, curNormX + dx)),
    normY: Math.min(1, Math.max(0, curNormY + dy)),
  };
}
