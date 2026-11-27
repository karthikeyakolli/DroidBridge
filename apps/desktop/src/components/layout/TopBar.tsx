import { Activity, Moon, Sparkles, Sun, Usb, Wifi } from "lucide-react";
import type {
  ConnectionSessionInfo,
  DesktopSettings,
  MirrorSessionInfo,
  ThemePreference,
} from "@droidbridge/shared-types";
import { IconButton, StatusIndicator } from "../ui";
import type { NavTab } from "./GlassSidebar";

interface TopBarProps {
  activeTab: NavTab;
  session: ConnectionSessionInfo;
  mirror: MirrorSessionInfo;
  settings: DesktopSettings;
  resolvedTheme: "dark" | "light";
  onChangeTheme: (next: ThemePreference) => void;
  onToggleReducedEffects: () => void;
  onOpenDiagnostics: () => void;
}

const TAB_TITLES: Record<NavTab, { title: string; subtitle: string }> = {
  home: {
    title: "Home",
    subtitle: "Your Android, Connected.",
  },
  play: {
    title: "Play",
    subtitle: "Live embedded Android screen with PC gameplay controls",
  },
  controls: {
    title: "Game Controls",
    subtitle: "Visual touch-mapping & profile studio",
  },
  devices: {
    title: "Devices",
    subtitle: "USB & wireless phone discovery and pairing",
  },
  settings: {
    title: "Settings",
    subtitle: "Appearance, streaming defaults, and local storage preferences",
  },
  diagnostics: {
    title: "Advanced Diagnostics",
    subtitle: "Technical ADB, decoder, WebSocket, WebGL2, and input telemetry",
  },
};

export function TopBar({
  activeTab,
  session,
  mirror,
  settings,
  resolvedTheme,
  onChangeTheme,
  onToggleReducedEffects,
  onOpenDiagnostics,
}: TopBarProps) {
  const meta = TAB_TITLES[activeTab];
  const isWifi = session.transport === "wifi-adb" || session.transport === "wifi-tcp";
  const phoneName = session.deviceStatus?.model ?? session.deviceStatus?.deviceName ?? null;
  const connTone =
    mirror.phase === "streaming" || session.phase === "connected"
      ? "ok"
      : session.phase === "error" || mirror.phase === "error"
        ? "err"
        : session.phase === "idle"
          ? "idle"
          : "warn";

  const connLabel =
    mirror.phase === "streaming"
      ? `${phoneName ?? "Phone"} · Live Screen`
      : session.phase === "connected"
        ? `${phoneName ?? "Phone"} · Ready`
        : session.phase === "awaiting_pairing" || session.phase === "authenticating"
          ? "Waiting for PIN"
          : session.phase === "error"
            ? "Connection Issue"
            : "No Phone Linked";

  const nextTheme: ThemePreference =
    resolvedTheme === "dark" ? "light" : "dark";

  return (
    <header className="app-topbar glass-regular">
      <div className="topbar-left">
        <h1 className="page-title">{meta.title}</h1>
        <span className="topbar-divider" aria-hidden="true" />
        <p className="topbar-subtitle">{meta.subtitle}</p>
      </div>

      <div className="topbar-right">
        <StatusIndicator
          tone={connTone}
          showDot
          icon={
            session.phase === "connected" || mirror.phase === "streaming" ? (
              isWifi ? <Wifi size={12} /> : <Usb size={12} />
            ) : undefined
          }
          label={connLabel}
        />

        <IconButton
          label={
            resolvedTheme === "dark"
              ? "Switch to Light theme"
              : "Switch to Dark theme"
          }
          size="sm"
          variant="tertiary"
          onClick={() => onChangeTheme(nextTheme)}
        >
          {resolvedTheme === "dark" ? <Sun size={16} /> : <Moon size={16} />}
        </IconButton>

        <IconButton
          label={
            settings.reducedVisualEffects
              ? "Reduced Visual Effects Enabled (click to restore glass)"
              : "Enable Reduced Visual Effects"
          }
          size="sm"
          variant="tertiary"
          active={Boolean(settings.reducedVisualEffects)}
          onClick={onToggleReducedEffects}
        >
          <Sparkles size={16} />
        </IconButton>

        {activeTab !== "diagnostics" && (
          <IconButton
            label="Open Advanced Diagnostics"
            size="sm"
            variant="tertiary"
            onClick={onOpenDiagnostics}
          >
            <Activity size={16} />
          </IconButton>
        )}
      </div>
    </header>
  );
}
