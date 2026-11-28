import { useCallback, useEffect, useRef, useState } from "react";
import {
  DEFAULT_COMPANION_PORT,
  type AdbDevice,
  type AdbEnvironmentStatus,
  type ConnectionSessionInfo,
  type ControlProfile,
  type ControlSessionStatus,
  type DesktopSettings,
  type KnownDevicePreference,
  type MirrorConfig,
  type MirrorEnvironmentStatus,
  type MirrorSessionInfo,
  type ThemePreference,
  type WirelessStateInfo,
} from "@droidbridge/shared-types";
import { bridgeApi, isTauriRuntime } from "./types/ipc";
import { AppShell, type NavTab } from "./components/layout";
import { GlassButton, GlassDialog } from "./components/ui";
import { HomeView } from "./components/HomeView";
import { MirrorView } from "./components/MirrorView";
import { ControlsView } from "./components/ControlsView";
import { DevicesView } from "./components/DevicesView";
import { SettingsView } from "./components/SettingsView";
import { DiagnosticsView } from "./components/DiagnosticsView";
import type { RenderTelemetry } from "./components/EmbeddedPhoneScreen";

const INITIAL_SESSION: ConnectionSessionInfo = {
  phase: "idle",
  transport: "usb-adb",
  deviceSerial: null,
  localPort: null,
  remotePort: DEFAULT_COMPANION_PORT,
  sessionId: null,
  connectedAtMs: null,
  lastPingRttMs: null,
  remainingAuthAttempts: null,
  deviceStatus: null,
  lastError: null,
};

const INITIAL_SETTINGS: DesktopSettings = {
  adbPathOverride: null,
  preferredLocalPort: DEFAULT_COMPANION_PORT,
  remoteCompanionPort: DEFAULT_COMPANION_PORT,
  autoRefreshDevices: true,
  refreshIntervalSeconds: 4,
  companionApkPathOverride: null,
  scrcpyPathOverride: null,
  theme: "dark",
  reducedVisualEffects: false,
  showOverlays: true,
  overlayOpacity: 0.78,
  playerSidebarOpen: true,
};

const DEFAULT_MIRROR_CONFIG: MirrorConfig = {
  maxSize: 1280,
  maxFps: 30,
  videoBitRate: "4M",
  fullscreen: false,
};

const INITIAL_MIRROR_SESSION: MirrorSessionInfo = {
  phase: "idle",
  deviceSerial: null,
  transport: "usb-adb",
  config: DEFAULT_MIRROR_CONFIG,
  pid: null,
  windowFound: false,
  fullscreen: false,
  streamWidth: null,
  streamHeight: null,
  orientation: "unknown",
  startedAtMs: null,
  lastError: null,
  recentLogs: [],
  wsPort: null,
  packetsReceived: 0,
  framesDecoded: 0,
  nonBlackFrames: 0,
  decoderName: null,
  diagnosticReason: null,
};

const INITIAL_CONTROL_STATUS: ControlSessionStatus = {
  active: false,
  mode: "edit",
  deviceSerial: null,
  profileId: null,
  profileName: null,
  displayWidth: null,
  displayHeight: null,
  orientation: "portrait",
  simultaneousTouchSupported: true,
  maxSimultaneousPointers: 8,
  activePointers: 0,
  activeKeys: [],
  mirrorWindowFocused: false,
  lastError: null,
};

const INITIAL_WIRELESS_STATE: WirelessStateInfo = {
  phase: "disconnected",
  selectedTransport: "usb",
  mdnsSupported: false,
  mdnsMessage: null,
  discoveredServices: [],
  activeSerial: null,
  activeHost: null,
  activePort: null,
  legacyTcpipActive: false,
  lastError: null,
  troubleshootingHint: null,
};

const INITIAL_RENDER_TELEMETRY: RenderTelemetry = {
  wsConnected: false,
  renderedFrames: 0,
  fps: 0,
  videoWidth: null,
  videoHeight: null,
  renderError: null,
};

export function App() {
  const [tab, setTab] = useState<NavTab>("home");
  const [env, setEnv] = useState<AdbEnvironmentStatus | null>(null);
  const [mirrorEnv, setMirrorEnv] = useState<MirrorEnvironmentStatus | null>(null);
  const [devices, setDevices] = useState<AdbDevice[]>([]);
  const [selectedSerial, setSelectedSerial] = useState<string | null>(null);
  const [session, setSession] = useState<ConnectionSessionInfo>(INITIAL_SESSION);
  const [mirror, setMirror] = useState<MirrorSessionInfo>(INITIAL_MIRROR_SESSION);
  const [mirrorConfig, setMirrorConfig] = useState<MirrorConfig>(DEFAULT_MIRROR_CONFIG);
  const [profiles, setProfiles] = useState<ControlProfile[]>([]);
  const [controlStatus, setControlStatus] =
    useState<ControlSessionStatus>(INITIAL_CONTROL_STATUS);
  const [wireless, setWireless] = useState<WirelessStateInfo>(INITIAL_WIRELESS_STATE);
  const [knownDevices, setKnownDevices] = useState<KnownDevicePreference[]>([]);
  const [settings, setSettings] = useState<DesktopSettings>(INITIAL_SETTINGS);
  const [showOverlays, setShowOverlays] = useState(true);
  const [overlayOpacity, setOverlayOpacity] = useState(0.78);
  const [renderTelemetry, setRenderTelemetry] = useState<RenderTelemetry>(
    INITIAL_RENDER_TELEMETRY,
  );
  const [busy, setBusy] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [startupNotice, setStartupNotice] = useState<string | null>(null);
  const [confirmDisconnectOpen, setConfirmDisconnectOpen] = useState(false);
  const didAutoConnectRef = useRef(false);

  const handleSelectTab = useCallback((nextTab: NavTab) => {
    setErrorMessage(null);
    setTab(nextTab);
  }, []);

  const syncAll = useCallback(async () => {
    if (!isTauriRuntime()) {
      setErrorMessage(
        "Desktop IPC unavailable: open DroidBridge via Tauri (`npm run tauri dev` or the compiled app).",
      );
      return;
    }
    try {
      const [
        nextStartupNotice,
        nextEnv,
        nextMirrorEnv,
        nextDevices,
        nextSession,
        nextMirror,
        nextProfiles,
        nextControl,
        nextWireless,
        nextKnown,
        nextSettings,
      ] = await Promise.all([
        bridgeApi.getStartupNotice().catch(() => null),
        bridgeApi.checkEnvironment(),
        bridgeApi.checkMirrorEnvironment(),
        bridgeApi.listDevices().catch(() => [] as AdbDevice[]),
        bridgeApi.getSessionState(),
        bridgeApi.getMirrorStatus(),
        bridgeApi.listControlProfiles(),
        bridgeApi.getControlStatus(),
        bridgeApi.getWirelessState(),
        bridgeApi.listKnownDevices(),
        bridgeApi.getSettings(),
      ]);
      if (nextStartupNotice) setStartupNotice(nextStartupNotice);
      setEnv(nextEnv);
      setMirrorEnv(nextMirrorEnv);
      setDevices(nextDevices);
      setSession(nextSession);
      setMirror(nextMirror);
      setProfiles(nextProfiles);
      setControlStatus(nextControl);
      setWireless(nextWireless);
      setKnownDevices(nextKnown);
      setSettings(nextSettings);
      if (typeof nextSettings.showOverlays === "boolean") {
        setShowOverlays(nextSettings.showOverlays);
      }
      if (typeof nextSettings.overlayOpacity === "number") {
        setOverlayOpacity(nextSettings.overlayOpacity);
      }
      setSelectedSerial((prev) => {
        if (prev && nextDevices.some((d) => d.serial === prev)) return prev;
        return nextDevices[0]?.serial ?? null;
      });
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    void (async () => {
      if (isTauriRuntime() && !didAutoConnectRef.current) {
        didAutoConnectRef.current = true;
        await bridgeApi.autoConnectKnownWireless().catch(() => null);
      }
      await syncAll();
    })();
  }, [syncAll]);

  useEffect(() => {
    if (!settings.autoRefreshDevices || !isTauriRuntime()) return;
    const shouldSyncSubsystems =
      wireless.phase === "connected" ||
      session.phase !== "idle" ||
      mirror.phase !== "idle" ||
      controlStatus.active;
    const timer = setInterval(() => {
      if (busy) return;
      void bridgeApi
        .listDevices()
        .then(async (nextDevices) => {
          setDevices(nextDevices);
          setSelectedSerial((prev) => {
            if (prev && nextDevices.some((d) => d.serial === prev)) return prev;
            return nextDevices[0]?.serial ?? null;
          });
          if (shouldSyncSubsystems) {
            const [w, s, m, c] = await Promise.all([
              bridgeApi.getWirelessState().catch(() => null),
              bridgeApi.getSessionState().catch(() => null),
              bridgeApi.getMirrorStatus().catch(() => null),
              bridgeApi.getControlStatus().catch(() => null),
            ]);
            if (w) setWireless(w);
            if (s) setSession(s);
            if (m) setMirror(m);
            if (c) setControlStatus(c);
          }
        })
        .catch(() => {});
    }, settings.refreshIntervalSeconds * 1000);
    return () => clearInterval(timer);
  }, [
    settings.autoRefreshDevices,
    settings.refreshIntervalSeconds,
    busy,
    wireless.phase,
    session.phase,
    mirror.phase,
    controlStatus.active,
  ]);

  useEffect(() => {
    const mirrorActive = mirror.phase !== "idle" && mirror.phase !== "error";
    const controlActive = controlStatus.active;
    if (!isTauriRuntime() || (!mirrorActive && !controlActive)) {
      return;
    }
    const timer = setInterval(() => {
      if (mirrorActive) {
        void bridgeApi
          .getMirrorStatus()
          .then((next) => setMirror(next))
          .catch(() => {});
      }
      if (controlActive) {
        void bridgeApi
          .getControlStatus()
          .then((next) => setControlStatus(next))
          .catch(() => {});
      }
    }, 600);
    return () => clearInterval(timer);
  }, [mirror.phase, controlStatus.active]);

  const activeProfile =
    profiles.find((p) => p.id === controlStatus.profileId) ?? profiles[0] ?? null;

  const runAction = async (fn: () => Promise<void>) => {
    setBusy(true);
    setErrorMessage(null);
    try {
      await fn();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
      if (isTauriRuntime()) {
        const [latestSession, latestMirror, latestControl, latestWireless] =
          await Promise.all([
            bridgeApi.getSessionState().catch(() => null),
            bridgeApi.getMirrorStatus().catch(() => null),
            bridgeApi.getControlStatus().catch(() => null),
            bridgeApi.getWirelessState().catch(() => null),
          ]);
        if (latestSession) setSession(latestSession);
        if (latestMirror) setMirror(latestMirror);
        if (latestControl) setControlStatus(latestControl);
        if (latestWireless) setWireless(latestWireless);
      }
    } finally {
      setBusy(false);
    }
  };

  const startPlaySession = useCallback(
    async (serial: string, configOverride?: MirrorConfig) => {
      const started = await bridgeApi.startMirroring(
        serial,
        configOverride ?? mirrorConfig,
      );
      setMirror(started);
      void (async () => {
        try {
          const nextControl = await bridgeApi.startControlSession(serial);
          if (nextControl.active && nextControl.mode !== "interact") {
            setControlStatus(await bridgeApi.setControlMode("interact"));
          } else {
            setControlStatus(nextControl);
          }
        } catch {
          // Video stream can run even if control initialization retries separately
        }
      })();
    },
    [mirrorConfig],
  );

  const executeDisconnectSession = () => {
    void runAction(async () => {
      setSession(await bridgeApi.disconnectSession());
      setMirror(await bridgeApi.getMirrorStatus());
      setControlStatus(await bridgeApi.getControlStatus());
      setRenderTelemetry(INITIAL_RENDER_TELEMETRY);
    });
  };

  const handleDisconnectSession = () => {
    const mirrorBusy = mirror.phase !== "idle" && mirror.phase !== "error";
    if (mirrorBusy || controlStatus.active) {
      setConfirmDisconnectOpen(true);
      return;
    }
    executeDisconnectSession();
  };

  const handleChangeTheme = (theme: ThemePreference) => {
    setSettings((prev) => {
      const next = { ...prev, theme };
      if (isTauriRuntime()) {
        void bridgeApi.updateSettings(next).then(setSettings).catch(() => {});
      }
      return next;
    });
  };

  const handleToggleReducedEffects = () => {
    setSettings((prev) => {
      const next = { ...prev, reducedVisualEffects: !prev.reducedVisualEffects };
      if (isTauriRuntime()) {
        void bridgeApi.updateSettings(next).then(setSettings).catch(() => {});
      }
      return next;
    });
  };

  const emitPlayerSyncCommand = useCallback(
    (
      kind:
        | "PLAYER_SET_OVERLAY_VISIBILITY"
        | "PLAYER_SET_OVERLAY_OPACITY"
        | "PLAYER_SELECT_PROFILE",
      payload: Record<string, unknown>,
    ) => {
      if (!isTauriRuntime()) return;
      void bridgeApi
        .sendDashboardToPlayerCommand({
          version: 1,
          messageId: `d2p-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
          sessionId: mirror.deviceSerial ?? session.deviceSerial ?? "none",
          kind,
          timestampMs: Date.now(),
          payload,
        })
        .catch(() => {});
    },
    [mirror.deviceSerial, session.deviceSerial],
  );

  const handleToggleOverlays = useCallback(() => {
    setShowOverlays((prev) => {
      const nextVal = !prev;
      emitPlayerSyncCommand("PLAYER_SET_OVERLAY_VISIBILITY", { visible: nextVal });
      setSettings((s) => {
        const updated = { ...s, showOverlays: nextVal };
        if (isTauriRuntime()) {
          void bridgeApi.updateSettings(updated).catch(() => {});
        }
        return updated;
      });
      return nextVal;
    });
  }, [emitPlayerSyncCommand]);

  const handleChangeOverlayOpacity = useCallback(
    (val: number) => {
      setOverlayOpacity(val);
      emitPlayerSyncCommand("PLAYER_SET_OVERLAY_OPACITY", { opacity: val });
      setSettings((s) => {
        const updated = { ...s, overlayOpacity: val };
        if (isTauriRuntime()) {
          void bridgeApi.updateSettings(updated).catch(() => {});
        }
        return updated;
      });
    },
    [emitPlayerSyncCommand],
  );

  const handleGoToPlay = () => {
    handleSelectTab("play");
    const readySerial =
      session.deviceSerial ??
      devices.find((d) => d.state === "device")?.serial ??
      null;
    if (readySerial && (mirror.phase === "idle" || mirror.phase === "error")) {
      void runAction(async () => {
        await startPlaySession(readySerial);
      });
    }
  };

  return (
    <AppShell
      activeTab={tab}
      onSelectTab={handleSelectTab}
      session={session}
      mirror={mirror}
      controlStatus={controlStatus}
      settings={settings}
      adbReady={env?.available ?? true}
      startupNotice={startupNotice}
      onDismissStartupNotice={() => setStartupNotice(null)}
      onChangeTheme={handleChangeTheme}
      onToggleReducedEffects={handleToggleReducedEffects}
    >

        {tab === "home" && (
          <HomeView
            env={env}
            devices={devices}
            selectedSerial={selectedSerial}
            session={session}
            wireless={wireless}
            knownDevices={knownDevices}
            busy={busy}
            errorMessage={errorMessage}
            onRefresh={() => void runAction(syncAll)}
            onGoToPlay={handleGoToPlay}
            onGoToDevices={() => handleSelectTab("devices")}
            onGoToDiagnostics={() => handleSelectTab("diagnostics")}
            onBeginConnection={(serial) =>
              void runAction(async () => {
                const next = await bridgeApi.smartConnectDevice(serial);
                setSession(next);
                await syncAll();
              })
            }
            onSubmitPairingCode={(code) =>
              void runAction(async () => {
                const next = await bridgeApi.submitPairingCode(code);
                setSession(next);
              })
            }
            onRefreshStatus={() =>
              void runAction(async () => {
                await bridgeApi.refreshDeviceStatus();
                setSession(await bridgeApi.getSessionState());
              })
            }
            onPing={() =>
              void runAction(async () => {
                await bridgeApi.pingCompanion();
                setSession(await bridgeApi.getSessionState());
              })
            }
            onDisconnect={handleDisconnectSession}
            onReconnectKnownWifi={(host, port) =>
              void runAction(async () => {
                const nextWireless = await bridgeApi.reconnectWirelessDevice(
                  host,
                  port,
                );
                setWireless(nextWireless);
                if (nextWireless.activeSerial) {
                  setSession(
                    await bridgeApi
                      .smartConnectDevice(nextWireless.activeSerial)
                      .catch(() => session),
                  );
                }
                await syncAll();
              })
            }
          />
        )}

        {tab === "play" && (
          <MirrorView
            devices={devices}
            selectedSerial={selectedSerial}
            mirrorEnv={mirrorEnv}
            mirror={mirror}
            config={mirrorConfig}
            profiles={profiles}
            activeProfile={activeProfile}
            controlStatus={controlStatus}
            renderTelemetry={renderTelemetry}
            showOverlays={showOverlays}
            overlayOpacity={overlayOpacity}
            busy={busy}
            errorMessage={errorMessage}
            onSelectSerial={setSelectedSerial}
            onChangeConfig={setMirrorConfig}
            onRefresh={() => void runAction(syncAll)}
            onStartMirroring={(serial) =>
              void runAction(async () => {
                await startPlaySession(serial);
              })
            }
            onStopMirroring={() =>
              void runAction(async () => {
                const stopped = await bridgeApi.stopMirroring();
                setMirror(stopped);
                setRenderTelemetry(INITIAL_RENDER_TELEMETRY);
              })
            }
            onToggleFullscreen={() =>
              void runAction(async () => {
                setMirror(await bridgeApi.toggleMirrorFullscreen());
              })
            }
            onToggleOverlays={handleToggleOverlays}
            onChangeOverlayOpacity={handleChangeOverlayOpacity}
            onSelectProfile={(id) =>
              void runAction(async () => {
                await bridgeApi.selectControlProfile(id);
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onStartControlSession={(serial) =>
              void runAction(async () => {
                setControlStatus(await bridgeApi.startControlSession(serial));
              })
            }
            onSetControlMode={(mode) =>
              void runAction(async () => {
                setControlStatus(await bridgeApi.setControlMode(mode));
              })
            }
            onGoToControls={() => handleSelectTab("controls")}
            onGoToDiagnostics={() => handleSelectTab("diagnostics")}
            onDispatchInput={(kind, code, pressed) => {
              void bridgeApi
                .dispatchInputEvent(kind, code, pressed)
                .catch((err) =>
                  setErrorMessage(err instanceof Error ? err.message : String(err)),
                );
            }}
            onDirectTouch={(normX, normY, action) => {
              void bridgeApi
                .injectDirectTouch(normX, normY, action)
                .catch((err) =>
                  setErrorMessage(err instanceof Error ? err.message : String(err)),
                );
            }}
            onReleaseAll={() => {
              void bridgeApi.releaseAllInputs().catch(() => {});
            }}
            onSaveProfile={(profile) =>
              void runAction(async () => {
                await bridgeApi.saveControlProfile(profile);
                setProfiles(await bridgeApi.listControlProfiles());
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onRenderTelemetry={setRenderTelemetry}
          />
        )}

        {tab === "controls" && (
          <ControlsView
            devices={devices}
            selectedSerial={selectedSerial}
            mirror={mirror}
            profiles={profiles}
            activeProfile={activeProfile}
            controlStatus={controlStatus}
            showOverlays={showOverlays}
            overlayOpacity={overlayOpacity}
            busy={busy}
            errorMessage={errorMessage}
            onSelectProfile={(id) =>
              void runAction(async () => {
                await bridgeApi.selectControlProfile(id);
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onCreateProfile={(name, targetAppId, refW, refH) =>
              void runAction(async () => {
                const created = await bridgeApi.createControlProfile(
                  name,
                  targetAppId,
                  refW,
                  refH,
                );
                await bridgeApi.selectControlProfile(created.id);
                setProfiles(await bridgeApi.listControlProfiles());
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onSaveProfile={(profile) =>
              void runAction(async () => {
                await bridgeApi.saveControlProfile(profile);
                setProfiles(await bridgeApi.listControlProfiles());
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onRenameProfile={(id, newName, targetAppId) =>
              void runAction(async () => {
                await bridgeApi.renameControlProfile(id, newName, targetAppId);
                setProfiles(await bridgeApi.listControlProfiles());
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onDuplicateProfile={(id, newName) =>
              void runAction(async () => {
                const dup = await bridgeApi.duplicateControlProfile(id, newName);
                await bridgeApi.selectControlProfile(dup.id);
                setProfiles(await bridgeApi.listControlProfiles());
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onDeleteProfile={(id) =>
              void runAction(async () => {
                const nextList = await bridgeApi.deleteControlProfile(id);
                setProfiles(nextList);
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onRestoreDefaults={() =>
              void runAction(async () => {
                await bridgeApi.restoreDefaultControlProfile();
                setProfiles(await bridgeApi.listControlProfiles());
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onExportProfile={async (id) => {
              return await bridgeApi.exportControlProfile(id);
            }}
            onImportProfile={(rawJson) =>
              void runAction(async () => {
                await bridgeApi.importControlProfile(rawJson);
                setProfiles(await bridgeApi.listControlProfiles());
                setControlStatus(await bridgeApi.getControlStatus());
              })
            }
            onStartControlSession={(serial) =>
              void runAction(async () => {
                setControlStatus(await bridgeApi.startControlSession(serial));
              })
            }
            onStopControlSession={() =>
              void runAction(async () => {
                setControlStatus(await bridgeApi.stopControlSession());
              })
            }
            onSetMode={(mode) =>
              void runAction(async () => {
                setControlStatus(await bridgeApi.setControlMode(mode));
              })
            }
            onToggleOverlays={handleToggleOverlays}
            onChangeOverlayOpacity={handleChangeOverlayOpacity}
            onDispatchInput={(kind, code, pressed) => {
              void bridgeApi
                .dispatchInputEvent(kind, code, pressed)
                .catch((err) =>
                  setErrorMessage(err instanceof Error ? err.message : String(err)),
                );
            }}
            onDirectTouch={(normX, normY, action) => {
              void bridgeApi
                .injectDirectTouch(normX, normY, action)
                .catch((err) =>
                  setErrorMessage(err instanceof Error ? err.message : String(err)),
                );
            }}
            onReleaseAll={() => {
              void bridgeApi.releaseAllInputs().catch(() => {});
            }}
          />
        )}

        {tab === "devices" && (
          <DevicesView
            env={env}
            devices={devices}
            selectedSerial={selectedSerial}
            session={session}
            wireless={wireless}
            knownDevices={knownDevices}
            busy={busy}
            onSelectSerial={setSelectedSerial}
            onRefresh={() => void runAction(syncAll)}
            onInstallCompanion={(serial) =>
              void runAction(async () => {
                await bridgeApi.installCompanion(serial);
                await syncAll();
              })
            }
            onLaunchCompanion={(serial) =>
              void runAction(async () => {
                await bridgeApi.launchCompanion(serial);
              })
            }
            onBeginConnection={(serial) =>
              void runAction(async () => {
                const next = await bridgeApi.smartConnectDevice(serial);
                setSession(next);
                await syncAll();
                handleSelectTab("home");
              })
            }
            onDisconnect={handleDisconnectSession}
            onDiscoverMdns={() =>
              void runAction(async () => {
                setWireless(await bridgeApi.discoverWirelessMdns());
              })
            }
            onPairWireless={(host, port, code) =>
              void runAction(async () => {
                setWireless(await bridgeApi.pairWirelessDevice(host, port, code));
              })
            }
            onConnectWireless={(host, port) =>
              void runAction(async () => {
                const nextWireless = await bridgeApi.connectWirelessDevice(
                  host,
                  port,
                );
                setWireless(nextWireless);
                await syncAll();
              })
            }
            onBootstrapLegacy={(usbSerial, port) =>
              void runAction(async () => {
                setWireless(
                  await bridgeApi.bootstrapLegacyWireless(usbSerial, port),
                );
                await syncAll();
              })
            }
            onDisconnectWireless={() =>
              void runAction(async () => {
                setWireless(await bridgeApi.disconnectWirelessDevice());
                await syncAll();
              })
            }
            onReconnectWireless={(host, port) =>
              void runAction(async () => {
                setWireless(await bridgeApi.reconnectWirelessDevice(host, port));
                await syncAll();
              })
            }
            onForgetKnownDevice={(serial) =>
              void runAction(async () => {
                setKnownDevices(await bridgeApi.forgetKnownDevice(serial));
              })
            }
          />
        )}

        {tab === "settings" && (
          <SettingsView
            settings={settings}
            mirrorConfig={mirrorConfig}
            showOverlays={showOverlays}
            overlayOpacity={overlayOpacity}
            busy={busy}
            onSave={(next) =>
              void runAction(async () => {
                const saved = await bridgeApi.updateSettings(next);
                setSettings(saved);
                await syncAll();
              })
            }
            onChangeMirrorConfig={setMirrorConfig}
            onToggleOverlays={handleToggleOverlays}
            onChangeOverlayOpacity={handleChangeOverlayOpacity}
            onOpenControls={() => handleSelectTab("controls")}
            onOpenDiagnostics={() => handleSelectTab("diagnostics")}
          />
        )}

        {tab === "diagnostics" && (
          <DiagnosticsView
            env={env}
            mirrorEnv={mirrorEnv}
            devices={devices}
            session={session}
            mirror={mirror}
            controlStatus={controlStatus}
            wireless={wireless}
            renderTelemetry={renderTelemetry}
            busy={busy}
            onRefresh={() => void runAction(syncAll)}
            onBeginDirectConnection={(host, port) =>
              void runAction(async () => {
                const next = await bridgeApi.beginDirectConnection(host, port);
                setSession(next);
              })
            }
          />
        )}

      <GlassDialog
        open={confirmDisconnectOpen}
        title="Disconnect Active Session?"
        description="Disconnecting will stop active screen streaming and game controls."
        onClose={() => setConfirmDisconnectOpen(false)}
        footer={
          <>
            <GlassButton variant="secondary" onClick={() => setConfirmDisconnectOpen(false)}>
              Keep Connected
            </GlassButton>
            <GlassButton
              variant="danger"
              onClick={() => {
                setConfirmDisconnectOpen(false);
                executeDisconnectSession();
              }}
            >
              Disconnect
            </GlassButton>
          </>
        }
      />
    </AppShell>
  );
}

export default App;
