/**
 * PlayerTopBar — slim HUD bar at the top of the player window.
 * Shows device name, stream status, FPS indicators, and window controls.
 */
import {
  Maximize2,
  Minimize2,
  PanelRightClose,
  PanelRightOpen,
  RefreshCw,
  Wifi,
  WifiOff,
} from "lucide-react";
import type { MirrorSessionInfo } from "@droidbridge/shared-types";
import type { RenderTelemetry } from "../EmbeddedPhoneScreen";

interface PlayerTopBarProps {
  mirror: MirrorSessionInfo;
  renderTelemetry: RenderTelemetry;
  isFullscreen: boolean;
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
  onToggleFullscreen: () => void;
  onSync: () => void;
}

function statusDot(phase: string, wsConnected: boolean) {
  if (phase === "streaming" && wsConnected) return "status-dot--ok";
  if (phase === "starting" || phase === "receiving_video") return "status-dot--warn";
  if (phase === "error") return "status-dot--err";
  return "status-dot--idle";
}

export function PlayerTopBar({
  mirror,
  renderTelemetry,
  isFullscreen,
  sidebarOpen,
  onToggleSidebar,
  onToggleFullscreen,
  onSync,
}: PlayerTopBarProps) {
  const streaming = mirror.phase === "streaming" && renderTelemetry.wsConnected;
  const fps = renderTelemetry.fps;
  const targetFps = mirror.config.maxFps;

  return (
    <div className="player-topbar">
      {/* Left: device + status */}
      <div className="player-topbar-left">
        <span
          className={`player-status-dot ${statusDot(mirror.phase, renderTelemetry.wsConnected)}`}
        />
        <span className="player-device-name">
          {mirror.deviceSerial
            ? `Android · ${mirror.deviceSerial.length > 20 ? mirror.deviceSerial.slice(0, 18) + "…" : mirror.deviceSerial}`
            : "DroidBridge Player"}
        </span>
        {mirror.streamWidth && mirror.streamHeight && (
          <span className="player-badge player-badge--dim">
            {mirror.streamWidth}×{mirror.streamHeight}
          </span>
        )}
        {mirror.orientation !== "unknown" && (
          <span className="player-badge player-badge--dim">
            {mirror.orientation === "landscape" ? "⟷ Landscape" : "↕ Portrait"}
          </span>
        )}
      </div>

      {/* Center: FPS */}
      <div className="player-topbar-center">
        {streaming ? (
          <>
            <span className="player-fps-badge">
              <span className="player-fps-label">TARGET</span>
              <span className="player-fps-value">{targetFps}</span>
            </span>
            <span className="player-fps-badge player-fps-badge--live">
              <span className="player-fps-label">ACTUAL</span>
              <span className="player-fps-value">{fps}</span>
            </span>
          </>
        ) : (
          <span className="player-badge player-badge--dim">
            {mirror.phase === "idle" ? "No Stream" : "Connecting…"}
          </span>
        )}
      </div>

      {/* Right: window controls */}
      <div className="player-topbar-right">
        {streaming ? (
          <Wifi size={15} className="player-conn-icon player-conn-icon--ok" />
        ) : (
          <WifiOff size={15} className="player-conn-icon player-conn-icon--off" />
        )}

        <button
          type="button"
          className="player-icon-btn"
          title="Refresh"
          onClick={onSync}
        >
          <RefreshCw size={14} />
        </button>

        <button
          type="button"
          className="player-icon-btn"
          title={sidebarOpen ? "Collapse sidebar" : "Expand sidebar"}
          onClick={onToggleSidebar}
        >
          {sidebarOpen ? <PanelRightClose size={14} /> : <PanelRightOpen size={14} />}
        </button>

        <button
          type="button"
          className="player-icon-btn"
          title={isFullscreen ? "Exit fullscreen (Esc)" : "Enter fullscreen"}
          onClick={onToggleFullscreen}
        >
          {isFullscreen ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
        </button>
      </div>
    </div>
  );
}
