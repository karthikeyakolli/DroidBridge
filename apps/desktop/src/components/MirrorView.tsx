import { useRef, useState } from "react";
import {
  AlertTriangle,
  Eye,
  EyeOff,
  Gamepad2,
  Maximize2,
  Minimize2,
  PanelRightClose,
  PanelRightOpen,
  Play,
  RefreshCw,
  RotateCw,
  Square,
} from "lucide-react";
import type {
  AdbDevice,
  ControlBinding,
  ControlMode,
  ControlProfile,
  ControlSessionStatus,
  InputTriggerKind,
  MirrorConfig,
  MirrorEnvironmentStatus,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";
import { EmbeddedPhoneScreen, type RenderTelemetry } from "./EmbeddedPhoneScreen";

interface MirrorViewProps {
  devices: AdbDevice[];
  selectedSerial: string | null;
  mirrorEnv: MirrorEnvironmentStatus | null;
  mirror: MirrorSessionInfo;
  config: MirrorConfig;
  profiles: ControlProfile[];
  activeProfile: ControlProfile | null;
  controlStatus: ControlSessionStatus;
  showOverlays: boolean;
  overlayOpacity: number;
  busy: boolean;
  errorMessage: string | null;
  onSelectSerial: (serial: string) => void;
  onChangeConfig: (next: MirrorConfig) => void;
  onRefresh: () => void;
  onStartMirroring: (serial: string) => void;
  onStopMirroring: () => void;
  onToggleFullscreen: () => void;
  onToggleOverlays: () => void;
  onChangeOverlayOpacity: (val: number) => void;
  onSelectProfile: (id: string) => void;
  onStartControlSession: (serial: string) => void;
  onSetControlMode: (mode: ControlMode) => void;
  onGoToControls: () => void;
  onGoToDiagnostics: () => void;
  onDispatchInput: (kind: InputTriggerKind, code: string, pressed: boolean) => void;
  onDirectTouch: (normX: number, normY: number, action: "down" | "move" | "up") => void;
  onReleaseAll: () => void;
  onSaveProfile: (profile: ControlProfile) => void;
  onRenderTelemetry: (metrics: RenderTelemetry) => void;
}

function humanMirrorStatus(mirror: MirrorSessionInfo, renderedFrames: number): {
  label: string;
  tone: "ok" | "warn" | "err" | "";
} {
  switch (mirror.phase) {
    case "discovering":
      return { label: "Discovering Phone", tone: "warn" };
    case "connecting":
      return { label: "Connecting", tone: "warn" };
    case "starting":
      return { label: "Starting Screen", tone: "warn" };
    case "receiving_video":
      return { label: "Receiving Video", tone: "warn" };
    case "streaming":
      return renderedFrames > 0
        ? { label: "Streaming Live", tone: "ok" }
        : { label: "Receiving Video", tone: "warn" };
    case "reconnecting":
      return { label: "Reconnecting", tone: "warn" };
    case "error":
      return { label: "Streaming Failed", tone: "err" };
    default:
      return { label: "Disconnected", tone: "" };
  }
}

export function MirrorView({
  devices,
  selectedSerial,
  mirrorEnv,
  mirror,
  config,
  profiles,
  activeProfile,
  controlStatus,
  showOverlays,
  overlayOpacity,
  busy,
  errorMessage,
  onSelectSerial,
  onChangeConfig,
  onRefresh,
  onStartMirroring,
  onStopMirroring,
  onToggleFullscreen,
  onToggleOverlays,
  onChangeOverlayOpacity,
  onSelectProfile,
  onStartControlSession,
  onSetControlMode,
  onGoToControls,
  onGoToDiagnostics,
  onDispatchInput,
  onDirectTouch,
  onReleaseAll,
  onSaveProfile,
  onRenderTelemetry,
}: MirrorViewProps) {
  const [showSidebar, setShowSidebar] = useState(true);
  const [renderedFrames, setRenderedFrames] = useState(0);
  const [renderError, setRenderError] = useState<string | null>(null);
  const [editOnPlay, setEditOnPlay] = useState(false);
  const [selectedBindingId, setSelectedBindingId] = useState<string | null>(
    activeProfile?.bindings[0]?.id ?? null,
  );
  const stageCardRef = useRef<HTMLDivElement | null>(null);

  const authorizedDevices = devices.filter((d) => d.state === "device");
  const activeDevice =
    devices.find((d) => d.serial === (mirror.deviceSerial ?? selectedSerial)) ??
    authorizedDevices[0] ??
    devices[0] ??
    null;

  const isActive =
    mirror.phase === "discovering" ||
    mirror.phase === "connecting" ||
    mirror.phase === "starting" ||
    mirror.phase === "receiving_video" ||
    mirror.phase === "streaming" ||
    mirror.phase === "reconnecting";

  const canStart =
    !busy &&
    !isActive &&
    Boolean(mirrorEnv?.available) &&
    activeDevice !== null &&
    activeDevice.state === "device";

  const statusBadge = humanMirrorStatus(mirror, renderedFrames);

  const handleFullscreen = () => {
    const el = stageCardRef.current;
    if (el) {
      if (!document.fullscreenElement) {
        void el.requestFullscreen?.().catch(() => {});
      } else {
        void document.exitFullscreen?.().catch(() => {});
      }
    }
    onToggleFullscreen();
  };

  const handleUpdateBinding = (id: string, patch: Partial<ControlBinding>) => {
    if (!activeProfile) return;
    onSaveProfile({
      ...activeProfile,
      bindings: activeProfile.bindings.map((b) => (b.id === id ? { ...b, ...patch } : b)),
    });
  };

  const diagnosticBanner =
    errorMessage ??
    mirror.lastError ??
    renderError ??
    (mirror.diagnosticReason === "all_black_frames"
      ? "Phone screen frames look dark or protected. Unlock your phone or check app screen-capture restrictions."
      : null);

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Play</h1>
          <p className="page-subtitle">
            Live embedded Android screen with keyboard, mouse, and touch controls.
          </p>
        </div>
        <div className="toolbar" style={{ flexWrap: "wrap" }}>
          <span className={`badge ${statusBadge.tone}`}>{statusBadge.label}</span>
          <span className="badge mono">
            <RotateCw size={11} />
            {mirror.orientation === "landscape" ? "Landscape" : "Portrait"}
          </span>

          <button type="button" className="btn" disabled={busy} onClick={onRefresh}>
            <RefreshCw size={14} />
          </button>

          <button type="button" className="btn" onClick={onToggleOverlays}>
            {showOverlays ? <Eye size={14} /> : <EyeOff size={14} />}
            <span>{showOverlays ? "Overlays On" : "Overlays Hidden"}</span>
          </button>

          <button type="button" className="btn" onClick={onGoToControls}>
            <Gamepad2 size={14} />
            <span>Edit Controls</span>
          </button>

          <button
            type="button"
            className="btn"
            disabled={!isActive}
            onClick={handleFullscreen}
          >
            {document.fullscreenElement ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
            <span>Fullscreen</span>
          </button>

          <button
            type="button"
            className="btn"
            onClick={() => setShowSidebar((v) => !v)}
          >
            {showSidebar ? <PanelRightClose size={14} /> : <PanelRightOpen size={14} />}
            <span>{showSidebar ? "Hide Panel" : "Show Panel"}</span>
          </button>

          {isActive ? (
            <button
              type="button"
              className="btn btn-danger"
              disabled={busy}
              onClick={onStopMirroring}
            >
              <Square size={14} />
              <span>Stop</span>
            </button>
          ) : (
            <button
              type="button"
              className="btn btn-primary"
              disabled={!canStart}
              onClick={() => activeDevice && onStartMirroring(activeDevice.serial)}
            >
              <Play size={14} />
              <span>Start Play</span>
            </button>
          )}
        </div>
      </header>

      {diagnosticBanner && (
        <div className="alert err">
          <div>
            <div className="alert-title">
              <AlertTriangle size={14} style={{ verticalAlign: "-2px", marginRight: 6 }} />
              Screen Stream Notice
            </div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              {diagnosticBanner}
            </div>
          </div>
          <button type="button" className="btn" onClick={onGoToDiagnostics}>
            Diagnostics
          </button>
        </div>
      )}

      <div className={`play-workspace ${!showSidebar ? "sidebar-hidden" : ""}`}>
        <section ref={stageCardRef} className="card play-stage-card">
          <div className="play-topbar">
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <strong>{activeDevice?.model ?? "No Phone Selected"}</strong>
              {mirror.streamWidth && mirror.streamHeight && (
                <span className="badge mono">
                  {mirror.streamWidth}×{mirror.streamHeight}
                </span>
              )}
              {controlStatus.active && (
                <span className={`badge ${controlStatus.mode === "interact" ? "ok" : "warn"}`}>
                  {controlStatus.mode === "interact" ? "Keyboard & Mouse Active" : "Edit Mode"}
                </span>
              )}
            </div>
            <div className="toolbar">
              {controlStatus.active && (
                <button
                  type="button"
                  className={`btn ${controlStatus.mode === "interact" ? "btn-primary" : ""}`}
                  onClick={() => {
                    const nextMode = controlStatus.mode === "interact" ? "edit" : "interact";
                    setEditOnPlay(nextMode === "edit");
                    onSetControlMode(nextMode);
                  }}
                >
                  {controlStatus.mode === "interact" ? "Controls: Play" : "Controls: Edit"}
                </button>
              )}
              {!controlStatus.active && isActive && activeDevice?.state === "device" && (
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={busy}
                  onClick={() => onStartControlSession(activeDevice.serial)}
                >
                  Enable Touch &amp; Key Input
                </button>
              )}
            </div>
          </div>

          <EmbeddedPhoneScreen
            mirror={mirror}
            controlStatus={controlStatus}
            activeProfile={activeProfile}
            showOverlays={showOverlays}
            overlayOpacity={overlayOpacity}
            allowEditOnStream={editOnPlay && controlStatus.mode === "edit"}
            selectedBindingId={selectedBindingId}
            onSelectBinding={setSelectedBindingId}
            onUpdateBinding={handleUpdateBinding}
            onDispatchInput={onDispatchInput}
            onDirectTouch={onDirectTouch}
            onReleaseAll={onReleaseAll}
            onStartMirror={
              canStart && activeDevice
                ? () => onStartMirroring(activeDevice.serial)
                : undefined
            }
            onRenderTelemetry={(m) => {
              setRenderedFrames(m.renderedFrames);
              setRenderError(m.renderError);
              onRenderTelemetry(m);
            }}
          />
        </section>

        {showSidebar && (
          <aside className="mirror-sidebar-panel">
            <section className="card">
              <div className="card-header">
                <div>
                  <h2 className="card-title">Controls &amp; Overlays</h2>
                  <p className="card-desc">Click phone screen to aim/tap or press keys</p>
                </div>
              </div>
              <div className="field-stack">
                <div className="field-group">
                  <label className="field-label" htmlFor="play-profile-select">
                    Control Profile
                  </label>
                  <select
                    id="play-profile-select"
                    className="input"
                    value={activeProfile?.id ?? ""}
                    onChange={(e) => onSelectProfile(e.target.value)}
                  >
                    {profiles.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                  </select>
                </div>

                <div className="field-group">
                  <label className="field-label" htmlFor="play-overlay-opacity">
                    Key Overlay Transparency ({Math.round(overlayOpacity * 100)}%)
                  </label>
                  <input
                    id="play-overlay-opacity"
                    type="range"
                    min={0.2}
                    max={1}
                    step={0.05}
                    value={overlayOpacity}
                    onChange={(e) => onChangeOverlayOpacity(Number(e.target.value))}
                  />
                </div>

                <div style={{ display: "flex", gap: 8 }}>
                  <button
                    type="button"
                    className="btn"
                    style={{ flex: 1 }}
                    onClick={onGoToControls}
                  >
                    Customize Keys
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={onReleaseAll}
                  >
                    Release Stuck Keys
                  </button>
                </div>
              </div>
            </section>

            <section className="card">
              <div className="card-header">
                <div>
                  <h2 className="card-title">Video Quality</h2>
                  <p className="card-desc">Defaults tuned for smooth 4 GB RAM playback</p>
                </div>
              </div>

              <div className="field-stack">
                <div className="field-group">
                  <label className="field-label" htmlFor="play-device-select">
                    Phone
                  </label>
                  <select
                    id="play-device-select"
                    className="input"
                    disabled={isActive || devices.length === 0}
                    value={activeDevice?.serial ?? ""}
                    onChange={(e) => onSelectSerial(e.target.value)}
                  >
                    {devices.length === 0 ? (
                      <option value="">No phones found</option>
                    ) : (
                      devices.map((d) => (
                        <option key={d.serial} value={d.serial}>
                          {d.model ?? "Android Phone"} ({d.state === "device" ? "Ready" : d.state})
                        </option>
                      ))
                    )}
                  </select>
                </div>

                <div className="field-group">
                  <label className="field-label" htmlFor="play-res-select">
                    Resolution
                  </label>
                  <select
                    id="play-res-select"
                    className="input"
                    disabled={isActive}
                    value={config.maxSize}
                    onChange={(e) =>
                      onChangeConfig({ ...config, maxSize: Number(e.target.value) })
                    }
                  >
                    <option value={720}>720p (Battery &amp; Low RAM)</option>
                    <option value={1080}>1080px</option>
                    <option value={1280}>1280px (Recommended Default)</option>
                    <option value={1600}>1600px</option>
                    <option value={1920}>1920px (Sharp HD)</option>
                    <option value={0}>Native Phone Resolution</option>
                  </select>
                </div>

                <div className="grid-2" style={{ gap: 8 }}>
                  <div className="field-group">
                    <label className="field-label" htmlFor="play-fps-select">
                      Frame Rate
                    </label>
                    <select
                      id="play-fps-select"
                      className="input"
                      disabled={isActive}
                      value={config.maxFps}
                      onChange={(e) =>
                        onChangeConfig({ ...config, maxFps: Number(e.target.value) })
                      }
                    >
                      <option value={24}>24 FPS</option>
                      <option value={30}>30 FPS</option>
                      <option value={45}>45 FPS</option>
                      <option value={60}>60 FPS</option>
                    </select>
                  </div>

                  <div className="field-group">
                    <label className="field-label" htmlFor="play-bitrate-select">
                      Bitrate
                    </label>
                    <select
                      id="play-bitrate-select"
                      className="input"
                      disabled={isActive}
                      value={config.videoBitRate}
                      onChange={(e) =>
                        onChangeConfig({ ...config, videoBitRate: e.target.value })
                      }
                    >
                      <option value="2M">2 Mbps</option>
                      <option value="4M">4 Mbps</option>
                      <option value="8M">8 Mbps</option>
                      <option value="12M">12 Mbps</option>
                    </select>
                  </div>
                </div>
              </div>
            </section>
          </aside>
        )}
      </div>
    </>
  );
}
