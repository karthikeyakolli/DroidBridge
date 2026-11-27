import {
  Activity,
  ChevronLeft,
  ChevronRight,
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
import { IconButton } from "../ui";

export type NavTab =
  | "home"
  | "play"
  | "controls"
  | "devices"
  | "settings"
  | "diagnostics";

interface GlassSidebarProps {
  activeTab: NavTab;
  collapsed: boolean;
  onToggleCollapse: () => void;
  onSelectTab: (tab: NavTab) => void;
  session: ConnectionSessionInfo;
  mirror: MirrorSessionInfo;
  controlStatus: ControlSessionStatus;
  adbReady: boolean;
}

export function getStatusDisplay(
  session: ConnectionSessionInfo,
  mirror: MirrorSessionInfo,
  controlStatus: ControlSessionStatus,
  adbReady: boolean,
): { label: string; tone: "ok" | "warn" | "err" | "idle"; detail: string } {
  if (mirror.phase === "streaming") {
    const suffix = controlStatus.active
      ? ` · ${controlStatus.mode === "interact" ? "Play Controls" : "Edit Controls"}`
      : "";
    return {
      label: "Playing Live",
      tone: "ok",
      detail: `${session.deviceStatus?.model ?? "Phone"}${suffix}`,
    };
  }
  if (
    mirror.phase === "starting" ||
    mirror.phase === "receiving_video" ||
    mirror.phase === "reconnecting"
  ) {
    return {
      label:
        mirror.phase === "receiving_video"
          ? "Receiving Video"
          : mirror.phase === "reconnecting"
            ? "Reconnecting"
            : "Starting Screen",
      tone: "warn",
      detail: session.deviceStatus?.model ?? "Preparing display...",
    };
  }
  if (!adbReady && session.phase === "idle") {
    return {
      label: "Setup Needed",
      tone: "err",
      detail: "Check Advanced Diagnostics",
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

const PRIMARY_NAV: Array<{
  id: Exclude<NavTab, "diagnostics">;
  label: string;
  Icon: typeof Home;
}> = [
  { id: "home", label: "Home", Icon: Home },
  { id: "play", label: "Play", Icon: MonitorPlay },
  { id: "controls", label: "Game Controls", Icon: Gamepad2 },
  { id: "devices", label: "Devices", Icon: Smartphone },
  { id: "settings", label: "Settings", Icon: Settings },
];

export function GlassSidebar({
  activeTab,
  collapsed,
  onToggleCollapse,
  onSelectTab,
  session,
  mirror,
  controlStatus,
  adbReady,
}: GlassSidebarProps) {
  const status = getStatusDisplay(session, mirror, controlStatus, adbReady);

  return (
    <aside
      className={`sidebar glass-regular ${collapsed ? "is-collapsed" : ""}`}
      aria-label="Application Sidebar"
    >
      <div className="sidebar-top">
        <div className="brand-bar">
          <div className="brand">
            <div className="brand-mark" aria-hidden="true">
              <Unplug size={18} />
            </div>
            {!collapsed && (
              <div className="brand-copy">
                <div className="brand-title">DroidBridge</div>
                <div className="brand-subtitle">Your Android, Connected.</div>
              </div>
            )}
          </div>
          {!collapsed && (
            <IconButton
              label="Collapse sidebar"
              size="sm"
              variant="tertiary"
              onClick={onToggleCollapse}
            >
              <ChevronLeft size={16} />
            </IconButton>
          )}
        </div>

        {collapsed && (
          <div className="collapse-expand-row">
            <IconButton
              label="Expand sidebar"
              size="sm"
              variant="tertiary"
              onClick={onToggleCollapse}
            >
              <ChevronRight size={16} />
            </IconButton>
          </div>
        )}

        <nav className="nav-list" aria-label="Primary Navigation">
          {PRIMARY_NAV.map(({ id, label, Icon }) => {
            const isActive = activeTab === id;
            return (
              <button
                key={id}
                type="button"
                className={`nav-item ${isActive ? "active" : ""}`}
                aria-current={isActive ? "page" : undefined}
                title={collapsed ? label : undefined}
                aria-label={label}
                onClick={() => onSelectTab(id)}
              >
                <Icon size={19} className="nav-icon" aria-hidden="true" />
                {!collapsed && <span className="nav-label">{label}</span>}
              </button>
            );
          })}
        </nav>
      </div>

      <div className="sidebar-footer">
        <div
          className="status-box glass-clear"
          title={`${status.label} — ${status.detail}`}
        >
          <div className="status-row">
            <span className={`status-dot ${status.tone}`} aria-hidden="true" />
            {!collapsed && <span className="status-label">{status.label}</span>}
          </div>
          {!collapsed && <div className="status-meta">{status.detail}</div>}
        </div>

        <button
          type="button"
          className={`nav-item nav-secondary ${activeTab === "diagnostics" ? "active" : ""}`}
          aria-current={activeTab === "diagnostics" ? "page" : undefined}
          title={collapsed ? "Advanced Diagnostics" : undefined}
          aria-label="Advanced Diagnostics"
          onClick={() => onSelectTab("diagnostics")}
        >
          <Activity size={17} className="nav-icon" aria-hidden="true" />
          {!collapsed && <span className="nav-label">Advanced Diagnostics</span>}
        </button>
      </div>
    </aside>
  );
}
