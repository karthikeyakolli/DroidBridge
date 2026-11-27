import { useEffect, useState, type ReactNode } from "react";
import type {
  ConnectionSessionInfo,
  ControlSessionStatus,
  DesktopSettings,
  MirrorSessionInfo,
  ThemePreference,
} from "@droidbridge/shared-types";
import { GlassButton, GlassSurface } from "../ui";
import { GlassSidebar, type NavTab } from "./GlassSidebar";
import { TopBar } from "./TopBar";
import { PageContainer } from "./PageContainer";

interface AppShellProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  session: ConnectionSessionInfo;
  mirror: MirrorSessionInfo;
  controlStatus: ControlSessionStatus;
  settings: DesktopSettings;
  adbReady: boolean;
  startupNotice: string | null;
  onDismissStartupNotice: () => void;
  onChangeTheme: (theme: ThemePreference) => void;
  onToggleReducedEffects: () => void;
  children: ReactNode;
}

export function AppShell({
  activeTab,
  onSelectTab,
  session,
  mirror,
  controlStatus,
  settings,
  adbReady,
  startupNotice,
  onDismissStartupNotice,
  onChangeTheme,
  onToggleReducedEffects,
  children,
}: AppShellProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [systemPrefersLight, setSystemPrefersLight] = useState<boolean>(() =>
    typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-color-scheme: light)").matches,
  );

  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const listener = (ev: MediaQueryListEvent) => setSystemPrefersLight(ev.matches);
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, []);

  const themePref: ThemePreference = settings.theme ?? "dark";
  const resolvedTheme: "dark" | "light" =
    themePref === "system" ? (systemPrefersLight ? "light" : "dark") : themePref;
  const reducedEffects = Boolean(settings.reducedVisualEffects);
  const isStreaming = mirror.phase === "streaming" || mirror.phase === "receiving_video";

  useEffect(() => {
    const root = document.documentElement;
    root.setAttribute("data-theme", resolvedTheme);
    root.setAttribute("data-reduced-effects", reducedEffects ? "true" : "false");
    root.setAttribute("data-streaming", isStreaming ? "true" : "false");
  }, [resolvedTheme, reducedEffects, isStreaming]);

  return (
    <div
      className={`app-shell ${collapsed ? "sidebar-collapsed" : ""}`}
      data-theme={resolvedTheme}
      data-streaming={isStreaming ? "true" : "false"}
    >
      <GlassSidebar
        activeTab={activeTab}
        collapsed={collapsed}
        onToggleCollapse={() => setCollapsed((v) => !v)}
        onSelectTab={onSelectTab}
        session={session}
        mirror={mirror}
        controlStatus={controlStatus}
        adbReady={adbReady}
      />

      <div className="shell-main-column">
        <TopBar
          activeTab={activeTab}
          session={session}
          mirror={mirror}
          settings={settings}
          resolvedTheme={resolvedTheme}
          onChangeTheme={onChangeTheme}
          onToggleReducedEffects={onToggleReducedEffects}
          onOpenDiagnostics={() => onSelectTab("diagnostics")}
        />

        <main className="main-area">
          {startupNotice && (
            <GlassSurface material="floating" padding="compact" radius="standard" className="alert warn">
              <div style={{ flex: 1 }}>
                <div className="alert-title">Local Storage Notice</div>
                <div className="alert-body">{startupNotice}</div>
              </div>
              <GlassButton variant="secondary" onClick={onDismissStartupNotice}>
                Dismiss
              </GlassButton>
            </GlassSurface>
          )}

          <PageContainer fullBleed={activeTab === "play"}>{children}</PageContainer>
        </main>
      </div>
    </div>
  );
}
