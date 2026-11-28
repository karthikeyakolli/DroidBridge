import { useRef, useState } from "react";
import {
  AlertTriangle,
  Eye,
  EyeOff,
  ExternalLink,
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
import { bridgeApi } from "../types/ipc";
import {
  GlassButton,
  GlassSelect,
  GlassSlider,
  GlassSurface,
  IconButton,
  SegmentedControl,
  StatusIndicator,
} from "./ui";
import { PlayerManagerSection } from "./PlayerManagerSection";

interface MirrorViewProps {
  devices: AdbDevice[];
  selectedSerial: string | null;
  mirrorEnv: MirrorEnvironmentStatus | null;
  mirror: MirrorSessionInfo;
  config: MirrorConfig;
  profiles: ControlProfile[];
  activeProfile: ControlProfile | null;
  controlStatus: ControlSessionStatus;
  renderTelemetry: RenderTelemetry;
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

type QualityPresetId = "smooth" | "balanced" | "high" | "custom";

const QUALITY_PRESETS: Record<
  Exclude<QualityPresetId, "custom">,
  { maxSize: number; maxFps: number; videoBitRate: string }
> = {
  smooth: { maxSize: 720, maxFps: 30, videoBitRate: "2M" },
  balanced: { maxSize: 1280, maxFps: 30, videoBitRate: "4M" },
  high: { maxSize: 1280, maxFps: 60, videoBitRate: "8M" },
};

function detectPreset(config: MirrorConfig): QualityPresetId {
  if (config.maxSize === 720 && config.maxFps === 30 && config.videoBitRate === "2M") {
    return "smooth";
  }
  if (config.maxSize === 1280 && config.maxFps === 30 && config.videoBitRate === "4M") {
    return "balanced";
  }
  if (config.maxSize === 1280 && config.maxFps === 60 && config.videoBitRate === "8M") {
    return "high";
  }
  return "custom";
}

function humanMirrorStatus(
  mirror: MirrorSessionInfo,
  renderedFrames: number,
): {
  label: string;
  tone: "ok" | "warn" | "err" | "idle";
} {
  switch (mirror.phase) {
    case "discovering":
    case "connecting":
      return { label: "Connecting", tone: "warn" };
    case "starting":
      return { label: "Starting", tone: "warn" };
    case "receiving_video":
      return { label: "Receiving Video", tone: "warn" };
    case "streaming":
      return renderedFrames > 0
        ? { label: "Streaming", tone: "ok" }
        : { label: "Starting", tone: "warn" };
    case "reconnecting":
      return { label: "Reconnecting", tone: "warn" };
    case "error":
      return { label: "Failed", tone: "err" };
    default:
      return { label: "Disconnected", tone: "idle" };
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
  renderTelemetry,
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
  const currentPreset = detectPreset(config);
  const selectedFps = isActive ? mirror.config.maxFps : config.maxFps;
  const achievedFps = isActive ? renderTelemetry.fps : 0;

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
      {diagnosticBanner && (
        <div className="alert err">
          <div>
            <div className="alert-title">
              <AlertTriangle size={15} />
              <span>Screen Stream Notice</span>
            </div>
            <div className="alert-body">{diagnosticBanner}</div>
          </div>
          <GlassButton variant="secondary" onClick={onGoToDiagnostics}>
            Diagnostics
          </GlassButton>
        </div>
      )}

      <div className={`play-workspace ${!showSidebar ? "sidebar-hidden" : ""}`}>
        <GlassSurface
          as="section"
          material="regular"
          padding="none"
          radius="panel"
          className="play-stage-card"
        >
          {/* Floating Clear Glass Play Toolbar (Never overlays or blurs video pixels) */}
          <div className="play-floating-toolbar glass-clear">
            <div className="play-metrics-strip">
              <strong style={{ fontSize: 14.5 }}>
                {activeDevice?.model ?? "No Phone Selected"}
              </strong>

              <StatusIndicator tone={statusBadge.tone} showDot label={statusBadge.label} />

              <StatusIndicator
                mono
                icon={<RotateCw size={11} />}
                label={mirror.orientation === "landscape" ? "Landscape" : "Portrait"}
              />

              {mirror.streamWidth && mirror.streamHeight && (
                <StatusIndicator mono label={`${mirror.streamWidth}×${mirror.streamHeight}`} />
              )}

              <div className="fps-pill tabular">
                <span className="fps-pill-label">Target FPS</span>
                <span className="fps-pill-value mono">{selectedFps}</span>
              </div>

              <div className="fps-pill tabular">
                <span className="fps-pill-label">Actual FPS</span>
                <span className={`fps-pill-value mono ${isActive && achievedFps > 0 ? "live" : ""}`}>
                  {isActive ? achievedFps : "—"}
                </span>
              </div>
            </div>

            <div className="toolbar">
              {controlStatus.active && (
                <GlassButton
                  variant={controlStatus.mode === "interact" ? "secondary" : "primary"}
                  onClick={() => {
                    const nextMode = controlStatus.mode === "interact" ? "edit" : "interact";
                    setEditOnPlay(nextMode === "edit");
                    onSetControlMode(nextMode);
                  }}
                >
                  {controlStatus.mode === "interact" ? "Controls: Play" : "Controls: Edit"}
                </GlassButton>
              )}

              {!controlStatus.active && isActive && activeDevice?.state === "device" && (
                <GlassButton
                  variant="secondary"
                  disabled={busy}
                  onClick={() => onStartControlSession(activeDevice.serial)}
                >
                  Enable Touch &amp; Key Input
                </GlassButton>
              )}

              <IconButton
                label="Refresh device list"
                size="sm"
                disabled={busy}
                onClick={onRefresh}
              >
                <RefreshCw size={15} />
              </IconButton>

              <GlassButton
                variant="secondary"
                icon={<ExternalLink size={14} />}
                disabled={!mirror.wsPort}
                onClick={() => {
                  void bridgeApi.openPlayerWindow().catch(() => {});
                }}
              >
                Pop Out
              </GlassButton>

              <GlassButton
                variant="secondary"
                icon={showOverlays ? <Eye size={15} /> : <EyeOff size={15} />}
                onClick={onToggleOverlays}
              >
                {showOverlays ? "Overlays On" : "Overlays Hidden"}
              </GlassButton>

              <GlassButton
                variant="secondary"
                icon={<Gamepad2 size={15} />}
                onClick={onGoToControls}
              >
                Edit Controls
              </GlassButton>

              <IconButton
                label="Toggle fullscreen"
                size="md"
                disabled={!isActive}
                onClick={handleFullscreen}
              >
                {document.fullscreenElement ? <Minimize2 size={17} /> : <Maximize2 size={17} />}
              </IconButton>

              <IconButton
                label={showSidebar ? "Collapse side panel" : "Expand side panel"}
                size="md"
                active={showSidebar}
                onClick={() => setShowSidebar((v) => !v)}
              >
                {showSidebar ? <PanelRightClose size={17} /> : <PanelRightOpen size={17} />}
              </IconButton>

              {isActive ? (
                <GlassButton
                  variant="danger"
                  disabled={busy}
                  icon={<Square size={14} />}
                  onClick={onStopMirroring}
                >
                  Stop
                </GlassButton>
              ) : (
                <GlassButton
                  variant="primary"
                  disabled={!canStart}
                  icon={<Play size={15} />}
                  onClick={() => activeDevice && onStartMirroring(activeDevice.serial)}
                >
                  Start Play
                </GlassButton>
              )}
            </div>
          </div>

          <div ref={stageCardRef} style={{ display: "flex", flex: 1, minHeight: 0 }}>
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
          </div>
        </GlassSurface>

        {showSidebar && (
          <aside className="mirror-sidebar-panel">
            <GlassSurface as="section" material="regular" padding="standard" radius="standard">
              <div className="card-header">
                <div>
                  <h2 className="card-title">Controls &amp; Overlays</h2>
                  <p className="card-desc">Click screen to touch or trigger mapped keys</p>
                </div>
                {controlStatus.active && (
                  <StatusIndicator
                    tone={controlStatus.mode === "interact" ? "ok" : "warn"}
                    label={controlStatus.mode === "interact" ? "Play Active" : "Edit Mode"}
                  />
                )}
              </div>

              <div className="field-stack">
                <GlassSelect
                  id="play-profile-select"
                  label="Control Profile"
                  value={activeProfile?.id ?? ""}
                  onChange={(e) => onSelectProfile(e.target.value)}
                >
                  {profiles.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </GlassSelect>

                <GlassSlider
                  id="play-overlay-opacity"
                  label="Key Overlay Opacity"
                  valueDisplay={`${Math.round(overlayOpacity * 100)}%`}
                  min={0.2}
                  max={1}
                  step={0.05}
                  value={overlayOpacity}
                  onChange={onChangeOverlayOpacity}
                />

                <div style={{ display: "flex", gap: 8 }}>
                  <GlassButton
                    variant="secondary"
                    style={{ flex: 1 }}
                    onClick={onGoToControls}
                  >
                    Customize Keys
                  </GlassButton>
                  <GlassButton variant="tertiary" onClick={onReleaseAll}>
                    Release Stuck Keys
                  </GlassButton>
                </div>
              </div>
            </GlassSurface>

            <GlassSurface as="section" material="regular" padding="standard" radius="standard">
              <div className="card-header">
                <div>
                  <h2 className="card-title">Stream Quality</h2>
                  <p className="card-desc">Choose a preset or customize encoder limits</p>
                </div>
                <StatusIndicator mono label={currentPreset.toUpperCase()} />
              </div>

              <div className="field-stack">
                <div className="field-group">
                  <span className="field-label">Quick Streaming Mode</span>
                  <SegmentedControl
                    ariaLabel="Streaming quality mode"
                    value={currentPreset === "custom" ? "balanced" : currentPreset}
                    disabled={isActive}
                    options={[
                      { value: "smooth", label: "Smooth" },
                      { value: "balanced", label: "Balanced" },
                      { value: "high", label: "High" },
                    ]}
                    onChange={(preset) =>
                      onChangeConfig({
                        ...config,
                        ...QUALITY_PRESETS[preset],
                      })
                    }
                  />
                </div>

                <GlassSelect
                  id="play-device-select"
                  label="Phone"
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
                </GlassSelect>

                <GlassSelect
                  id="play-res-select"
                  label="Resolution"
                  disabled={isActive}
                  value={config.maxSize}
                  onChange={(e) =>
                    onChangeConfig({ ...config, maxSize: Number(e.target.value) })
                  }
                >
                  <option value={720}>720p (Smooth / Low RAM)</option>
                  <option value={1080}>1080px</option>
                  <option value={1280}>1280px (Balanced Default)</option>
                  <option value={1600}>1600px</option>
                  <option value={1920}>1920px (Sharp HD)</option>
                  <option value={0}>Native Phone Resolution</option>
                </GlassSelect>

                <div className="grid-2" style={{ gap: 10 }}>
                  <GlassSelect
                    id="play-fps-select"
                    label="Target FPS"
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
                  </GlassSelect>

                  <GlassSelect
                    id="play-bitrate-select"
                    label="Bitrate"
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
                  </GlassSelect>
                </div>
              </div>
            </GlassSurface>

            {/* ── Player Manager ── */}
            <GlassSurface as="section" material="regular" padding="standard" radius="standard">
              <div className="card-header">
                <div>
                  <h2 className="card-title">Player Window</h2>
                  <p className="card-desc">Independent Android gaming display</p>
                </div>
              </div>
              <PlayerManagerSection mirror={mirror} />
            </GlassSurface>
          </aside>
        )}
      </div>
    </>
  );
}
