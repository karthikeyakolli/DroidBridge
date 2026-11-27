import {
  Activity,
  Gamepad2,
  Home,
  MonitorPlay,
  Settings,
  Smartphone,
  Unplug,
} from "lucide-react";
import type {
  ConnectionSessionInfo,
  ControlSessionStatus,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";

export type NavTab = "home" | "play" | "controls" | "devices" | "settings" | "diagnostics";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  session: ConnectionSessionInfo;
  mirror: MirrorSessionInfo;
  controlStatus: ControlSessionStatus;
  adbReady: boolean;
}

function getStatusDisplay(
  session: ConnectionSessionInfo,
  mirror: MirrorSessionInfo,
  controlStatus: ControlSessionStatus,
  adbReady: boolean,
): { label: string; tone: "ok" | "warn" | "err" | "idle"; detail: string } {
  if (mirror.phase === "streaming") {
    const suffix = controlStatus.active
      ? ` · ${controlStatus.mode === "interact" ? "Play Controls On" : "Edit Controls"}`
      : "";
    return {
      label: "Playing Live",
      tone: "ok",
      detail: `${session.deviceStatus?.model ?? "Phone"} · ${mirror.streamWidth ?? "?"}×${mirror.streamHeight ?? "?"}${suffix}`,
    };
  }
  if (
    mirror.phase === "starting" ||
    mirror.phase === "receiving_video" ||
    mirror.phase === "reconnecting"
  ) {
    return {
      label: mirror.phase === "receiving_video" ? "Receiving Video" : "Starting Screen",
      tone: "warn",
      detail: session.deviceStatus?.model ?? "Preparing display...",
    };
  }
  if (!adbReady && session.phase === "idle") {
    return {
      label: "Setup Needed",
      tone: "err",
      detail: "Open Diagnostics",
    };
  }
  switch (session.phase) {
    case "connected":
      return {
        label: "Phone Linked",
        tone: "ok",
        detail: session.deviceStatus?.model ?? "Ready to Play",
      };
    case "awaiting_pairing":
    case "authenticating":
      return {
        label: "Enter PIN",
        tone: "warn",
        detail: "Check phone screen",
      };
    case "forwarding":
    case "connecting":
    case "discovering":
      return {
        label: "Connecting",
        tone: "warn",
        detail: "Linking phone...",
      };
    case "error":
      return {
        label: "Connection Issue",
        tone: "err",
        detail: "Check phone & retry",
      };
    default:
      return {
        label: "Not Connected",
        tone: "idle",
        detail: "Plug in USB or use Wi-Fi",
      };
  }
}

export function Sidebar({
  activeTab,
  onSelectTab,
  session,
  mirror,
  controlStatus,
  adbReady,
}: SidebarProps) {
  const status = getStatusDisplay(session, mirror, controlStatus, adbReady);

  return (
    <aside className="sidebar">
      <div>
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            <Unplug size={16} />
          </div>
          <div>
            <div className="brand-title">DroidBridge</div>
            <div className="brand-subtitle">Phone Gaming &amp; Link</div>
          </div>
        </div>

        <nav className="nav-list" aria-label="Primary Navigation">
          <button
            type="button"
            className={`nav-item ${activeTab === "home" ? "active" : ""}`}
            onClick={() => onSelectTab("home")}
          >
            <Home size={15} />
            <span>Home</span>
          </button>
          <button
            type="button"
            className={`nav-item ${activeTab === "play" ? "active" : ""}`}
            onClick={() => onSelectTab("play")}
          >
            <MonitorPlay size={15} />
            <span>Play</span>
          </button>
          <button
            type="button"
            className={`nav-item ${activeTab === "controls" ? "active" : ""}`}
            onClick={() => onSelectTab("controls")}
          >
            <Gamepad2 size={15} />
            <span>Game Controls</span>
          </button>
          <button
            type="button"
            className={`nav-item ${activeTab === "devices" ? "active" : ""}`}
            onClick={() => onSelectTab("devices")}
          >
            <Smartphone size={15} />
            <span>Devices</span>
          </button>
          <button
            type="button"
            className={`nav-item ${activeTab === "settings" ? "active" : ""}`}
            onClick={() => onSelectTab("settings")}
          >
            <Settings size={15} />
            <span>Settings</span>
          </button>
        </nav>
      </div>

      <div className="sidebar-footer">
        <div className="status-box">
          <div className="status-row">
            <span className={`status-dot ${status.tone}`} />
            <span className="status-label">{status.label}</span>
          </div>
          <div className="status-meta">{status.detail}</div>
        </div>
        <button
          type="button"
          className={`nav-item ${activeTab === "diagnostics" ? "active" : ""}`}
          style={{ marginTop: 8, fontSize: 12 }}
          onClick={() => onSelectTab("diagnostics")}
        >
          <Activity size={13} />
          <span>Advanced Diagnostics</span>
        </button>
      </div>
    </aside>
  );
}
