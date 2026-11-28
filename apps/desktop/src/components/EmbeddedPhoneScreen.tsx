import { useEffect, useRef, useState } from "react";
import type {
  ControlBinding,
  ControlProfile,
  ControlSessionStatus,
  InputTriggerKind,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";
import {
  applyPointerLockDelta,
  clientPointToNormalized,
  computeContainedVideoRect,
} from "../utils/coordinateTransform";

export interface RenderTelemetry {
  wsConnected: boolean;
  renderedFrames: number;
  fps: number;
  videoWidth: number | null;
  videoHeight: number | null;
  renderError: string | null;
  wsFramesReceived?: number;
  uniqueSeqRendered?: number;
  staleFrames?: number;
  avgUploadMs?: number;
  avgDrawMs?: number;
  avgFrameGapMs?: number;
  maxFrameGapMs?: number;
}

interface EmbeddedPhoneScreenProps {
  mirror: MirrorSessionInfo;
  controlStatus: ControlSessionStatus;
  activeProfile: ControlProfile | null;
  showOverlays: boolean;
  overlayOpacity: number;
  allowEditOnStream?: boolean;
  selectedBindingId?: string | null;
  onSelectBinding?: (id: string) => void;
  onUpdateBinding?: (id: string, patch: Partial<ControlBinding>) => void;
  onDispatchInput: (kind: InputTriggerKind, code: string, pressed: boolean) => void;
  onDirectTouch: (normX: number, normY: number, action: "down" | "move" | "up") => void;
  onReleaseAll: () => void;
  onRenderTelemetry?: (metrics: RenderTelemetry) => void;
  onStartMirror?: () => void;
  captureScreenshotSeq?: number;
  onScreenshotCaptured?: (dataUrl: string) => void;
}

const VERT_SRC = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = vec2((a_pos.x + 1.0) * 0.5, 1.0 - (a_pos.y + 1.0) * 0.5);
  gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

const FRAG_SRC = `#version 300 es
precision mediump float;
in vec2 v_uv;
uniform sampler2D u_texY;
uniform sampler2D u_texU;
uniform sampler2D u_texV;
out vec4 outColor;
void main() {
  float y = texture(u_texY, v_uv).r;
  float u = texture(u_texU, v_uv).r - 0.5;
  float v = texture(u_texV, v_uv).r - 0.5;
  float yScaled = (y - 0.062745) * 1.16438;
  float r = yScaled + 1.59603 * v;
  float g = yScaled - 0.39176 * u - 0.81297 * v;
  float b = yScaled + 2.01723 * u;
  outColor = vec4(clamp(vec3(r, g, b), 0.0, 1.0), 1.0);
}`;

const VIDEO_FRAME_MAGIC = 0x44425631;

function formatTriggerShort(code: string): string {
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  if (code === "MouseLeft") return "LMB";
  if (code === "MouseRight") return "RMB";
  if (code === "MouseMiddle") return "MMB";
  if (code === "Space") return "SPACE";
  return code;
}

export function EmbeddedPhoneScreen({
  mirror,
  controlStatus,
  activeProfile,
  showOverlays,
  overlayOpacity,
  allowEditOnStream = false,
  selectedBindingId = null,
  onSelectBinding,
  onUpdateBinding,
  onDispatchInput,
  onDirectTouch,
  onReleaseAll,
  onRenderTelemetry,
  onStartMirror,
  captureScreenshotSeq = 0,
  onScreenshotCaptured,
}: EmbeddedPhoneScreenProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const frameBoxRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const telemetryRef = useRef(onRenderTelemetry);
  telemetryRef.current = onRenderTelemetry;
  const captureNextFrameRef = useRef(false);
  const onScreenshotCapturedRef = useRef(onScreenshotCaptured);
  onScreenshotCapturedRef.current = onScreenshotCaptured;

  useEffect(() => {
    if (captureScreenshotSeq > 0) {
      captureNextFrameRef.current = true;
    }
  }, [captureScreenshotSeq]);

  const [dims, setDims] = useState<{ w: number; h: number }>({
    w: mirror.streamWidth ?? 576,
    h: mirror.streamHeight ?? 1280,
  });
  const [stageSize, setStageSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [wsConnected, setWsConnected] = useState(false);
  const [renderedCount, setRenderedCount] = useState(0);
  const [focused, setFocused] = useState(false);
  const pointerDownRef = useRef(false);
  const lockNormRef = useRef<{ x: number; y: number }>({ x: 0.5, y: 0.5 });
  const dimsRef = useRef(dims);
  dimsRef.current = dims;
  const onDirectTouchRef = useRef(onDirectTouch);
  onDirectTouchRef.current = onDirectTouch;
  const dragEditRef = useRef<{
    kind: "move" | "resize";
    id: string;
    sx: number;
    sy: number;
    ox: number;
    oy: number;
    ow: number;
    oh: number;
  } | null>(null);

  useEffect(() => {
    if (mirror.streamWidth && mirror.streamHeight) {
      setDims({ w: mirror.streamWidth, h: mirror.streamHeight });
    }
  }, [mirror.streamWidth, mirror.streamHeight]);

  // Measure the inner stage content box on every window/sidebar resize or DPI change
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const updateSize = () => {
      const style = window.getComputedStyle(el);
      const padX =
        parseFloat(style.paddingLeft || "0") + parseFloat(style.paddingRight || "0");
      const padY =
        parseFloat(style.paddingTop || "0") + parseFloat(style.paddingBottom || "0");
      const w = Math.max(0, el.clientWidth - padX);
      const h = Math.max(0, el.clientHeight - padY);
      setStageSize((prev) => (prev.w === w && prev.h === h ? prev : { w, h }));
    };
    updateSize();
    const ro = new ResizeObserver(updateSize);
    ro.observe(el);
    window.addEventListener("resize", updateSize);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", updateSize);
    };
  }, []);

  const isStreamActive =
    mirror.phase === "starting" ||
    mirror.phase === "receiving_video" ||
    mirror.phase === "streaming" ||
    mirror.phase === "reconnecting";

  // WebGL2 YUV420p shader + WebSocket Binary Stream Client
  useEffect(() => {
    const wsPort = mirror.wsPort;

    if (!wsPort || !isStreamActive) {
      setWsConnected(false);
      setRenderedCount(0);
      telemetryRef.current?.({
        wsConnected: false,
        renderedFrames: 0,
        fps: 0,
        videoWidth: null,
        videoHeight: null,
        renderError: null,
      });
      return;
    }

    const canvas = canvasRef.current;
    if (!canvas) return;
    const gl = canvas.getContext("webgl2", {
      alpha: false,
      antialias: false,
      preserveDrawingBuffer: false,
      powerPreference: "high-performance",
    });
    if (!gl) {
      const err = "WebGL2 rendering surface could not be initialized.";
      telemetryRef.current?.({
        wsConnected: false,
        renderedFrames: 0,
        fps: 0,
        videoWidth: null,
        videoHeight: null,
        renderError: err,
      });
      return;
    }

    const compileShader = (type: number, src: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        throw new Error(gl.getShaderInfoLog(s) ?? "Shader compile error");
      }
      return s;
    };

    let program: WebGLProgram;
    try {
      const vs = compileShader(gl.VERTEX_SHADER, VERT_SRC);
      const fs = compileShader(gl.FRAGMENT_SHADER, FRAG_SRC);
      program = gl.createProgram()!;
      gl.attachShader(program, vs);
      gl.attachShader(program, fs);
      gl.linkProgram(program);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
    } catch (err) {
      telemetryRef.current?.({
        wsConnected: false,
        renderedFrames: 0,
        fps: 0,
        videoWidth: null,
        videoHeight: null,
        renderError: err instanceof Error ? err.message : String(err),
      });
      return;
    }

    gl.useProgram(program);
    const quad = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, quad);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
      gl.STATIC_DRAW,
    );
    const posLoc = gl.getAttribLocation(program, "a_pos");
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);

    const makePlaneTex = (unit: number, uniformName: string) => {
      const tex = gl.createTexture()!;
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.uniform1i(gl.getUniformLocation(program, uniformName), unit);
      return tex;
    };

    const texY = makePlaneTex(0, "u_texY");
    const texU = makePlaneTex(1, "u_texU");
    const texV = makePlaneTex(2, "u_texV");
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);

    let texW = 0;
    let texH = 0;
    let totalFrames = 0;
    let wsFramesReceived = 0;
    let uniqueSeqRendered = 0;
    let staleFrames = 0;
    let lastSeqRendered = 0;
    let uploadSumMs = 0;
    let drawSumMs = 0;
    let prevFrameNow = 0;
    let frameGapSumMs = 0;
    let maxFrameGapMs = 0;
    let fpsCounter = 0;
    let lastFpsStamp = performance.now();
    let currentFps = 0;
    let closed = false;

    const ws = new WebSocket(`ws://127.0.0.1:${wsPort}`);
    ws.binaryType = "arraybuffer";

    ws.onopen = () => {
      if (closed) return;
      setWsConnected(true);
    };

    ws.onerror = () => {
      if (closed) return;
      setWsConnected(false);
    };

    ws.onclose = () => {
      if (closed) return;
      setWsConnected(false);
    };

    ws.onmessage = (ev) => {
      if (closed || !(ev.data instanceof ArrayBuffer) || ev.data.byteLength < 20) {
        return;
      }
      const view = new DataView(ev.data);
      const magic = view.getUint32(0, true);
      if (magic !== VIDEO_FRAME_MAGIC) return;

      const w = view.getUint32(4, true);
      const h = view.getUint32(8, true);
      const seqLo = view.getUint32(12, true);
      const seqHi = view.getUint32(16, true);
      const frameSeq = seqHi * 4294967296 + seqLo;
      if (w <= 0 || h <= 0) return;

      const cw = Math.floor(w / 2);
      const ch = Math.floor(h / 2);
      const yLen = w * h;
      const uvLen = cw * ch;
      const header = 20;
      if (ev.data.byteLength < header + yLen + uvLen * 2) return;

      wsFramesReceived += 1;
      if (frameSeq === lastSeqRendered && lastSeqRendered > 0) {
        staleFrames += 1;
        return;
      }
      if (frameSeq > 1 && frameSeq < lastSeqRendered && w === texW && h === texH) {
        staleFrames += 1;
        return;
      }

      const bytes = new Uint8Array(ev.data);
      const yPlane = bytes.subarray(header, header + yLen);
      const uPlane = bytes.subarray(header + yLen, header + yLen + uvLen);
      const vPlane = bytes.subarray(header + yLen + uvLen, header + yLen + uvLen * 2);

      const uploadT0 = performance.now();
      if (w !== texW || h !== texH) {
        texW = w;
        texH = h;
        canvas.width = w;
        canvas.height = h;
        gl.viewport(0, 0, w, h);
        setDims({ w, h });

        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, texY);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, w, h, 0, gl.RED, gl.UNSIGNED_BYTE, yPlane);

        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, texU);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, cw, ch, 0, gl.RED, gl.UNSIGNED_BYTE, uPlane);

        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, texV);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, cw, ch, 0, gl.RED, gl.UNSIGNED_BYTE, vPlane);
      } else {
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, texY);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RED, gl.UNSIGNED_BYTE, yPlane);

        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, texU);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, cw, ch, gl.RED, gl.UNSIGNED_BYTE, uPlane);

        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, texV);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, cw, ch, gl.RED, gl.UNSIGNED_BYTE, vPlane);
      }
      const uploadMs = performance.now() - uploadT0;
      uploadSumMs += uploadMs;

      const drawT0 = performance.now();
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      const drawMs = performance.now() - drawT0;
      drawSumMs += drawMs;

      if (captureNextFrameRef.current) {
        captureNextFrameRef.current = false;
        try {
          const dataUrl = canvas.toDataURL("image/png");
          onScreenshotCapturedRef.current?.(dataUrl);
        } catch {
          // ignore readback errors
        }
      }

      lastSeqRendered = frameSeq;
      uniqueSeqRendered += 1;
      totalFrames += 1;
      fpsCounter += 1;
      const now = performance.now();
      if (prevFrameNow > 0) {
        const gap = now - prevFrameNow;
        frameGapSumMs += gap;
        if (gap > maxFrameGapMs) maxFrameGapMs = gap;
      }
      prevFrameNow = now;
      if (now - lastFpsStamp >= 1000) {
        currentFps = Math.round((fpsCounter * 1000) / (now - lastFpsStamp));
        fpsCounter = 0;
        lastFpsStamp = now;
        setRenderedCount(totalFrames);
        telemetryRef.current?.({
          wsConnected: true,
          renderedFrames: totalFrames,
          fps: currentFps,
          videoWidth: w,
          videoHeight: h,
          renderError: null,
          wsFramesReceived,
          uniqueSeqRendered,
          staleFrames,
          avgUploadMs: Number((uploadSumMs / totalFrames).toFixed(3)),
          avgDrawMs: Number((drawSumMs / totalFrames).toFixed(3)),
          avgFrameGapMs: totalFrames > 1 ? Number((frameGapSumMs / (totalFrames - 1)).toFixed(2)) : 0,
          maxFrameGapMs: Number(maxFrameGapMs.toFixed(2)),
        });
      } else if (totalFrames === 1) {
        setRenderedCount(1);
        telemetryRef.current?.({
          wsConnected: true,
          renderedFrames: 1,
          fps: 1,
          videoWidth: w,
          videoHeight: h,
          renderError: null,
          wsFramesReceived,
          uniqueSeqRendered,
          staleFrames,
          avgUploadMs: Number(uploadMs.toFixed(3)),
          avgDrawMs: Number(drawMs.toFixed(3)),
          avgFrameGapMs: 0,
          maxFrameGapMs: 0,
        });
      }
    };

    return () => {
      closed = true;
      ws.close();
      gl.deleteTexture(texY);
      gl.deleteTexture(texU);
      gl.deleteTexture(texV);
      gl.deleteBuffer(quad);
      gl.deleteProgram(program);
    };
  }, [mirror.wsPort, isStreamActive]);

  // Drag/resize overlays on top of live phone screen when editing
  useEffect(() => {
    if (!allowEditOnStream || !onUpdateBinding) return;
    const onMove = (ev: MouseEvent) => {
      const op = dragEditRef.current;
      const box = frameBoxRef.current?.getBoundingClientRect();
      if (!op || !box || box.width <= 0 || box.height <= 0) return;
      const dx = (ev.clientX - op.sx) / box.width;
      const dy = (ev.clientY - op.sy) / box.height;
      if (op.kind === "move") {
        onUpdateBinding(op.id, {
          x: Number(Math.min(1, Math.max(0, op.ox + dx)).toFixed(4)),
          y: Number(Math.min(1, Math.max(0, op.oy + dy)).toFixed(4)),
        });
      } else {
        onUpdateBinding(op.id, {
          width: Number(Math.min(0.8, Math.max(0.04, op.ow + dx)).toFixed(4)),
          height: Number(Math.min(0.8, Math.max(0.04, op.oh + dy)).toFixed(4)),
        });
      }
    };
    const onUp = () => {
      dragEditRef.current = null;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [allowEditOnStream, onUpdateBinding]);

  const toNormalized = (clientX: number, clientY: number): [number, number] | null => {
    const rect = frameBoxRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return null;
    const pt = clientPointToNormalized(
      clientX,
      clientY,
      rect,
      dimsRef.current.w,
      dimsRef.current.h,
    );
    return pt ? [pt.normX, pt.normY] : null;
  };

  // Window-level drag move & release so dragging past the phone frame edge never drops "up"
  useEffect(() => {
    const onWinMove = (e: MouseEvent) => {
      if (!pointerDownRef.current) return;
      if (document.pointerLockElement) {
        const rect = frameBoxRef.current?.getBoundingClientRect();
        if (!rect) return;
        const next = applyPointerLockDelta(
          lockNormRef.current.x,
          lockNormRef.current.y,
          e.movementX,
          e.movementY,
          rect.width,
          rect.height,
        );
        lockNormRef.current = { x: next.normX, y: next.normY };
        onDirectTouchRef.current(next.normX, next.normY, "move");
        return;
      }
      const pt = toNormalized(e.clientX, e.clientY);
      if (pt) {
        onDirectTouchRef.current(pt[0], pt[1], "move");
      }
    };
    const onWinUp = (e: MouseEvent) => {
      if (!pointerDownRef.current) return;
      pointerDownRef.current = false;
      if (document.pointerLockElement) {
        onDirectTouchRef.current(lockNormRef.current.x, lockNormRef.current.y, "up");
        return;
      }
      const pt = toNormalized(e.clientX, e.clientY);
      if (pt) {
        onDirectTouchRef.current(pt[0], pt[1], "up");
      }
    };
    window.addEventListener("mousemove", onWinMove);
    window.addEventListener("mouseup", onWinUp);
    return () => {
      window.removeEventListener("mousemove", onWinMove);
      window.removeEventListener("mouseup", onWinUp);
    };
  }, []);

  const isStreaming = mirror.phase === "streaming" && renderedCount > 0;
  const fitted =
    stageSize.w > 0 && stageSize.h > 0
      ? computeContainedVideoRect(stageSize.w, stageSize.h, dims.w, dims.h)
      : null;
  const aspectStyle =
    fitted && fitted.width > 0 && fitted.height > 0
      ? {
          width: `${Math.floor(fitted.width)}px`,
          height: `${Math.floor(fitted.height)}px`,
        }
      : { aspectRatio: `${dims.w} / ${dims.h}` };

  return (
    <div
      ref={containerRef}
      className={`embedded-stage ${focused ? "focused" : ""}`}
      tabIndex={0}
      onFocus={() => setFocused(true)}
      onBlur={() => {
        setFocused(false);
        if (pointerDownRef.current) {
          pointerDownRef.current = false;
        }
        onReleaseAll();
      }}
      onContextMenu={(e) => e.preventDefault()}
      onKeyDown={(e) => {
        if (allowEditOnStream || !controlStatus.active || controlStatus.mode !== "interact") {
          return;
        }
        e.preventDefault();
        if (e.repeat) return;
        onDispatchInput("key", e.code, true);
      }}
      onKeyUp={(e) => {
        if (allowEditOnStream || !controlStatus.active || controlStatus.mode !== "interact") {
          return;
        }
        e.preventDefault();
        onDispatchInput("key", e.code, false);
      }}
    >
      <div
        ref={frameBoxRef}
        className="embedded-phone-frame"
        style={aspectStyle}
        onMouseDown={(e) => {
          containerRef.current?.focus();
          if (allowEditOnStream) return;
          if (e.button === 2 && controlStatus.active && controlStatus.mode === "interact") {
            onDispatchInput("mouse", "MouseRight", true);
            return;
          }
          if (e.button === 0 && controlStatus.active) {
            if (document.pointerLockElement) {
              pointerDownRef.current = true;
              onDirectTouch(lockNormRef.current.x, lockNormRef.current.y, "down");
              return;
            }
            const pt = toNormalized(e.clientX, e.clientY);
            if (pt) {
              pointerDownRef.current = true;
              lockNormRef.current = { x: pt[0], y: pt[1] };
              onDirectTouch(pt[0], pt[1], "down");
            }
          }
        }}
        onMouseUp={(e) => {
          if (allowEditOnStream) return;
          if (e.button === 2 && controlStatus.active && controlStatus.mode === "interact") {
            onDispatchInput("mouse", "MouseRight", false);
          }
        }}
      >
        <canvas ref={canvasRef} className="embedded-video-canvas" />

        {!isStreaming && (
          <div className="embedded-video-placeholder">
            <div className="embedded-placeholder-title">
              {mirror.phase === "starting"
                ? "Starting Android Screen..."
                : mirror.phase === "receiving_video"
                  ? "Receiving First Frame..."
                  : mirror.phase === "reconnecting"
                    ? "Reconnecting Video Stream..."
                    : mirror.phase === "error"
                      ? "Screen Stream Stopped"
                      : "Android Screen Ready"}
            </div>
            <div className="embedded-placeholder-sub">
              {mirror.lastError
                ? mirror.lastError
                : mirror.phase === "idle"
                  ? "Connect your phone and click Start Play to view your live Android screen right here."
                  : wsConnected
                    ? "Decoding incoming video frames..."
                    : "Establishing local display pipeline..."}
            </div>
            {mirror.phase === "idle" && onStartMirror && (
              <button type="button" className="btn btn-primary" onClick={onStartMirror}>
                Start Play View
              </button>
            )}
          </div>
        )}

        {isStreaming &&
          showOverlays &&
          activeProfile &&
          activeProfile.bindings
            .filter((b) => b.enabled)
            .map((binding) => {
              const isPressed =
                controlStatus.activeKeys.includes(binding.trigger.code) ||
                (binding.directionKeys &&
                  (controlStatus.activeKeys.includes(binding.directionKeys.up) ||
                    controlStatus.activeKeys.includes(binding.directionKeys.down) ||
                    controlStatus.activeKeys.includes(binding.directionKeys.left) ||
                    controlStatus.activeKeys.includes(binding.directionKeys.right)));
              const isSelected = binding.id === selectedBindingId;

              return (
                <div
                  key={binding.id}
                  style={{
                    left: `${binding.x * 100}%`,
                    top: `${binding.y * 100}%`,
                    width: `${binding.width * 100}%`,
                    height: `${binding.height * 100}%`,
                    opacity: overlayOpacity,
                    pointerEvents: allowEditOnStream ? "auto" : "none",
                  }}
                  className={`control-marker live-overlay ${
                    binding.actionType === "directional" ? "directional" : ""
                  } ${isSelected ? "selected" : ""} ${isPressed ? "active-press" : ""}`}
                  onMouseDown={(ev) => {
                    if (!allowEditOnStream) return;
                    ev.stopPropagation();
                    onSelectBinding?.(binding.id);
                    dragEditRef.current = {
                      kind: "move",
                      id: binding.id,
                      sx: ev.clientX,
                      sy: ev.clientY,
                      ox: binding.x,
                      oy: binding.y,
                      ow: binding.width,
                      oh: binding.height,
                    };
                  }}
                >
                  {binding.actionType === "directional" && binding.directionKeys ? (
                    <div className="dpad-chip-grid">
                      <span>{formatTriggerShort(binding.directionKeys.up)}</span>
                      <span>
                        {formatTriggerShort(binding.directionKeys.left)}·
                        {formatTriggerShort(binding.directionKeys.down)}·
                        {formatTriggerShort(binding.directionKeys.right)}
                      </span>
                    </div>
                  ) : (
                    <>
                      <span className="marker-key mono">
                        {formatTriggerShort(binding.trigger.code)}
                      </span>
                      <span className="marker-title">{binding.label}</span>
                    </>
                  )}
                  {allowEditOnStream && isSelected && (
                    <div
                      className="marker-resize"
                      onMouseDown={(ev) => {
                        ev.stopPropagation();
                        dragEditRef.current = {
                          kind: "resize",
                          id: binding.id,
                          sx: ev.clientX,
                          sy: ev.clientY,
                          ox: binding.x,
                          oy: binding.y,
                          ow: binding.width,
                          oh: binding.height,
                        };
                      }}
                    />
                  )}
                </div>
              );
            })}
      </div>
    </div>
  );
}
