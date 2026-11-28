/**
 * PlayerSidebar — collapsible vertical gaming toolbar.
 *
 * Sections:
 *   A. WINDOW CONTROLS     (fullscreen, cursor lock, always-on-top, collapse)
 *   B. PERFORMANCE         (FPS, resolution, preset badge)
 *   C. GAMING CONTROLS     (overlay toggle, opacity, profile select, edit mode)
 *   D. ANDROID UTILITIES   (Back, Home, Recents, Power, Screenshot)
 *   E. AUDIO               (Honest status: unavailable in current stream)
 */
import { useState } from "react";
import {
  Activity,
  ArrowLeft,
  Camera,
  ChevronRight,
  Crosshair,
  Edit3,
  Eye,
  EyeOff,
  Gamepad2,
  Home,
  Layers,
  LayoutGrid,
  Maximize2,
  Pin,
  Plus,
  Power,
  RefreshCw,
  Sliders,
  VolumeX,
} from "lucide-react";
import type {
  ControlProfile,
  ControlSessionStatus,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";
import type { RenderTelemetry } from "../EmbeddedPhoneScreen";
import { bridgeApi, isTauriRuntime } from "../../types/ipc";

type SidebarSection = "window" | "perf" | "controls" | "android" | "audio" | null;

interface PlayerSidebarProps {
  mirror: MirrorSessionInfo;
  controlStatus: ControlSessionStatus;
  profiles: ControlProfile[];
  activeProfile: ControlProfile | null;
  renderTelemetry: RenderTelemetry;
  showOverlays: boolean;
  overlayOpacity: number;
  isActive: boolean;
  alwaysOnTop: boolean;
  cursorLocked: boolean;
  editMode: boolean;
  onToggleOverlays: () => void;
  onChangeOverlayOpacity: (val: number) => void;
  onSelectProfile: (id: string) => void;
  onReleaseAll: () => void;
  onToggleFullscreen: () => void;
  onToggleAlwaysOnTop: () => void;
  onToggleCursorLock: () => void;
  onToggleEditMode: () => void;
  onAddTapPoint: () => void;
  onCaptureScreenshot: () => void;
  onSync: () => void;
  onCollapse: () => void;
}

function SidebarIcon({
  icon,
  label,
  onClick,
  active,
  danger,
}: {
  icon: React.ReactNode;
  label: string;
  onClick?: () => void;
  active?: boolean;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      className={`psb-icon-btn ${active ? "psb-icon-btn--active" : ""} ${danger ? "psb-icon-btn--danger" : ""}`}
      title={label}
      onClick={onClick}
    >
      {icon}
      <span className="psb-icon-label">{label}</span>
    </button>
  );
}

function SidebarSection({
  id,
  icon,
  label,
  open,
  onToggle,
  children,
}: {
  id: SidebarSection;
  icon: React.ReactNode;
  label: string;
  open: boolean;
  onToggle: (id: SidebarSection) => void;
  children: React.ReactNode;
}) {
  return (
    <div className="psb-section">
      <button
        type="button"
        className={`psb-section-header ${open ? "psb-section-header--open" : ""}`}
        onClick={() => onToggle(id)}
      >
        <span className="psb-section-icon">{icon}</span>
        <span className="psb-section-label">{label}</span>
        <ChevronRight
          size={12}
          className={`psb-section-chevron ${open ? "psb-section-chevron--open" : ""}`}
        />
      </button>
      {open && <div className="psb-section-body">{children}</div>}
    </div>
  );
}

export function PlayerSidebar({
  mirror,
  controlStatus,
  profiles,
  activeProfile,
  renderTelemetry,
  showOverlays,
  overlayOpacity,
  isActive,
  alwaysOnTop,
  cursorLocked,
  editMode,
  onToggleOverlays,
  onChangeOverlayOpacity,
  onSelectProfile,
  onReleaseAll,
  onToggleFullscreen,
  onToggleAlwaysOnTop,
  onToggleCursorLock,
  onToggleEditMode,
  onAddTapPoint,
  onCaptureScreenshot,
  onSync,
  onCollapse,
}: PlayerSidebarProps) {
  const [openSection, setOpenSection] = useState<SidebarSection>("perf");

  const toggleSection = (id: SidebarSection) =>
    setOpenSection((prev) => (prev === id ? null : id));

  const fps = renderTelemetry.fps;
  const targetFps = mirror.config.maxFps;

  const sendKeyevent = async (keycode: number) => {
    if (!isTauriRuntime()) return;
    await bridgeApi.sendAndroidKeyevent(keycode).catch(() => {});
  };

  return (
    <aside className="player-sidebar">
      {/* Collapse handle */}
      <button
        type="button"
        className="psb-collapse-btn"
        title="Collapse sidebar"
        onClick={onCollapse}
      >
        <ChevronRight size={14} />
      </button>

      {/* Quick-action icon strip */}
      <div className="psb-quick-strip">
        <SidebarIcon
          icon={<Maximize2 size={16} />}
          label="Fullscreen"
          onClick={onToggleFullscreen}
        />
        <SidebarIcon
          icon={showOverlays ? <Eye size={16} /> : <EyeOff size={16} />}
          label={showOverlays ? "Overlays" : "Hidden"}
          active={showOverlays}
          onClick={onToggleOverlays}
        />
        <SidebarIcon
          icon={<Camera size={16} />}
          label="Shot"
          onClick={onCaptureScreenshot}
        />
        <SidebarIcon
          icon={<Crosshair size={16} />}
          label={cursorLocked ? "Unlock" : "Lock"}
          active={cursorLocked}
          onClick={onToggleCursorLock}
        />
      </div>

      <div className="psb-divider" />

      {/* ── PERFORMANCE ── */}
      <SidebarSection
        id="perf"
        icon={<Activity size={14} />}
        label="Performance"
        open={openSection === "perf"}
        onToggle={toggleSection}
      >
        <div className="psb-perf-grid">
          <div className="psb-perf-cell">
            <span className="psb-perf-label">TARGET FPS</span>
            <span className="psb-perf-value">{targetFps}</span>
          </div>
          <div className="psb-perf-cell">
            <span className="psb-perf-label">ACTUAL FPS</span>
            <span
              className={`psb-perf-value ${isActive && fps > 0 ? "psb-perf-value--live" : ""}`}
            >
              {isActive ? fps : "—"}
            </span>
          </div>
          {mirror.streamWidth && mirror.streamHeight && (
            <div className="psb-perf-cell psb-perf-cell--wide">
              <span className="psb-perf-label">RESOLUTION</span>
              <span className="psb-perf-value">
                {mirror.streamWidth}×{mirror.streamHeight}
              </span>
            </div>
          )}
          <div className="psb-perf-cell psb-perf-cell--wide">
            <span className="psb-perf-label">PRESET</span>
            <span className="psb-perf-value psb-perf-value--preset">
              {mirror.config.videoBitRate} · {mirror.config.maxSize}px
            </span>
          </div>
          {renderTelemetry.avgFrameGapMs !== undefined &&
            renderTelemetry.avgFrameGapMs > 0 && (
              <div className="psb-perf-cell psb-perf-cell--wide">
                <span className="psb-perf-label">AVG FRAME GAP</span>
                <span className="psb-perf-value">
                  {renderTelemetry.avgFrameGapMs.toFixed(1)} ms
                </span>
              </div>
            )}
        </div>
      </SidebarSection>

      {/* ── GAMING CONTROLS ── */}
      <SidebarSection
        id="controls"
        icon={<Gamepad2 size={14} />}
        label="Controls"
        open={openSection === "controls"}
        onToggle={toggleSection}
      >
        <div className="psb-field-stack">
          <label className="psb-label">Control Profile</label>
          <select
            className="psb-select"
            value={activeProfile?.id ?? ""}
            onChange={(e) => onSelectProfile(e.target.value)}
          >
            {profiles.length === 0 && <option value="">No profiles</option>}
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>

          <label className="psb-label">
            Overlay Opacity — {Math.round(overlayOpacity * 100)}%
          </label>
          <input
            type="range"
            className="psb-slider"
            min={0.2}
            max={1}
            step={0.05}
            value={overlayOpacity}
            onChange={(e) => onChangeOverlayOpacity(Number(e.target.value))}
          />

          <button type="button" className="psb-btn" onClick={onToggleEditMode}>
            <Edit3 size={13} /> {editMode ? "Done Editing Keys" : "Edit Overlays"}
          </button>

          <button type="button" className="psb-btn" onClick={onAddTapPoint}>
            <Plus size={13} /> Add Tap Point
          </button>

          <button type="button" className="psb-btn" onClick={onReleaseAll}>
            Release Stuck Keys
          </button>
        </div>
      </SidebarSection>

      {/* ── ANDROID UTILITIES ── */}
      <SidebarSection
        id="android"
        icon={<Layers size={14} />}
        label="Android"
        open={openSection === "android"}
        onToggle={toggleSection}
      >
        <div className="psb-android-grid">
          <button
            type="button"
            className="psb-android-btn"
            title="Back (KEYCODE_BACK)"
            onClick={() => void sendKeyevent(4)}
          >
            <ArrowLeft size={16} />
            <span>Back</span>
          </button>
          <button
            type="button"
            className="psb-android-btn"
            title="Home (KEYCODE_HOME)"
            onClick={() => void sendKeyevent(3)}
          >
            <Home size={16} />
            <span>Home</span>
          </button>
          <button
            type="button"
            className="psb-android-btn"
            title="Recents (KEYCODE_APP_SWITCH)"
            onClick={() => void sendKeyevent(187)}
          >
            <LayoutGrid size={16} />
            <span>Recents</span>
          </button>
          <button
            type="button"
            className="psb-android-btn"
            title="Power (KEYCODE_POWER)"
            onClick={() => void sendKeyevent(26)}
          >
            <Power size={16} />
            <span>Power</span>
          </button>
        </div>
        <div className="psb-android-info">
          {mirror.orientation !== "unknown" && (
            <span className="psb-badge">
              {mirror.orientation === "landscape" ? "⟷ Landscape" : "↕ Portrait"}
            </span>
          )}
          {controlStatus.active && (
            <span className="psb-badge psb-badge--ok">Input Active</span>
          )}
        </div>
      </SidebarSection>

      {/* ── WINDOW ── */}
      <SidebarSection
        id="window"
        icon={<Sliders size={14} />}
        label="Window"
        open={openSection === "window"}
        onToggle={toggleSection}
      >
        <div className="psb-field-stack">
          <button type="button" className="psb-btn" onClick={onToggleFullscreen}>
            <Maximize2 size={13} /> Toggle Fullscreen
          </button>
          <button type="button" className="psb-btn" onClick={onToggleCursorLock}>
            <Crosshair size={13} /> {cursorLocked ? "Unlock Cursor (Esc)" : "Lock Cursor"}
          </button>
          <button type="button" className="psb-btn" onClick={onToggleAlwaysOnTop}>
            <Pin size={13} /> {alwaysOnTop ? "Unpin Window" : "Always on Top"}
          </button>
          <button type="button" className="psb-btn" onClick={onCollapse}>
            <ChevronRight size={13} /> Collapse Sidebar
          </button>
        </div>
      </SidebarSection>

      {/* ── AUDIO ── */}
      <SidebarSection
        id="audio"
        icon={<VolumeX size={14} />}
        label="Audio"
        open={openSection === "audio"}
        onToggle={toggleSection}
      >
        <p className="psb-label" style={{ lineHeight: 1.45 }}>
          Android audio forwarding is disabled in the current scrcpy stream (`audio=false`).
        </p>
      </SidebarSection>

      {/* Connection indicator at bottom */}
      <div className="psb-footer">
        <span
          className={`psb-conn-dot ${renderTelemetry.wsConnected ? "psb-conn-dot--ok" : "psb-conn-dot--off"}`}
        />
        <span className="psb-conn-label">
          {renderTelemetry.wsConnected
            ? `${renderTelemetry.renderedFrames} frames`
            : "No signal"}
        </span>
        <button type="button" className="psb-icon-sm" title="Sync" onClick={onSync}>
          <RefreshCw size={11} />
        </button>
      </div>
    </aside>
  );
}
