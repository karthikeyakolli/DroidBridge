import {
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

export type NavTab = "home" | "mirror" | "controls" | "devices" | "settings";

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
      ? ` · ${controlStatus.mode === "interact" ? "Input Live" : "Input Edit"}`
      : "";
    return {
      label: "Mirroring Live",
      tone: "ok",
      detail: `${mirror.deviceSerial ?? "Android"} · ${mirror.streamWidth ?? "?"}x${mirror.streamHeight ?? "?"}${suffix}`,
    };
  }
  if (controlStatus.active) {
    return {
      label: controlStatus.mode === "interact" ? "Controls Active" : "Controls Ready",
      tone: "ok",
      detail: `${controlStatus.deviceSerial ?? "Android"} · ${controlStatus.profileName ?? "Profile"}`,
    };
  }
  if (mirror.phase === "starting") {
    return {
      label: "Starting Mirror",
      tone: "warn",
      detail: mirror.deviceSerial ?? "Launching scrcpy",
    };
  }
  if (!adbReady && session.phase === "idle") {
    return {
      label: "ADB Missing",
      tone: "err",
      detail: "Install platform-tools",
    };
  }
  const isMockLoopback = session.deviceSerial?.startsWith("loopback:") ?? false;
  switch (session.phase) {
    case "connected":
      return {
        label: isMockLoopback ? "Connected (Test Mode)" : "Connected",
        tone: "ok",
        detail: session.deviceStatus?.model ?? session.deviceSerial ?? "Session active",
      };
    case "awaiting_pairing":
    case "authenticating":
      return {
        label: "Awaiting Pairing",
        tone: "warn",
        detail: session.deviceSerial ?? `127.0.0.1:${session.localPort ?? ""}`,
      };
    case "forwarding":
    case "connecting":
    case "discovering":
      return {
        label: "Connecting",
        tone: "warn",
        detail: session.deviceSerial ?? "Establishing link",
      };
    case "error":
      return {
        label: "Attention Needed",
        tone: "err",
        detail: session.lastError ?? "Connection failed",
      };
    default:
      return {
        label: "Disconnected",
        tone: "idle",
        detail: "No active bridge",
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
            <div className="brand-subtitle">V1.0 · USB &amp; Wi-Fi</div>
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
            className={`nav-item ${activeTab === "mirror" ? "active" : ""}`}
            onClick={() => onSelectTab("mirror")}
          >
            <MonitorPlay size={15} />
            <span>Mirror</span>
          </button>
          <button
            type="button"
            className={`nav-item ${activeTab === "controls" ? "active" : ""}`}
            onClick={() => onSelectTab("controls")}
          >
            <Gamepad2 size={15} />
            <span>Controls</span>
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
      </div>
    </aside>
  );
}
