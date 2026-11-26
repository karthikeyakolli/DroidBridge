import { useCallback, useEffect, useState } from "react";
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
  type WirelessStateInfo,
} from "@droidbridge/shared-types";
import { bridgeApi, isTauriRuntime } from "./types/ipc";
import { Sidebar, type NavTab } from "./components/Sidebar";
import { HomeView } from "./components/HomeView";
import { MirrorView } from "./components/MirrorView";
import { ControlsView } from "./components/ControlsView";
import { DevicesView } from "./components/DevicesView";
import { SettingsView } from "./components/SettingsView";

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
  const [busy, setBusy] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [startupNotice, setStartupNotice] = useState<string | null>(null);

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
      setSelectedSerial((prev) => {
        if (prev && nextDevices.some((d) => d.serial === prev)) return prev;
        return nextDevices[0]?.serial ?? null;
      });
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    void syncAll();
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
    const mirrorActive =
      mirror.phase === "starting" || mirror.phase === "streaming";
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
    }, 650);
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

  const handleDisconnectSession = () => {
    const mirrorBusy = mirror.phase === "starting" || mirror.phase === "streaming";
    if ((mirrorBusy || controlStatus.active) && !window.confirm("Disconnecting will also stop active screen mirroring and input controls. Continue?")) {
      return;
    }
    void runAction(async () => {
      setSession(await bridgeApi.disconnectSession());
      setMirror(await bridgeApi.getMirrorStatus());
      setControlStatus(await bridgeApi.getControlStatus());
    });
  };

  return (
    <div className="app-shell">
      <Sidebar
        activeTab={tab}
        onSelectTab={handleSelectTab}
        session={session}
        mirror={mirror}
        controlStatus={controlStatus}
        adbReady={env?.available ?? true}
      />

      <main className="main-area">
        {startupNotice && (
          <div className="alert warn" style={{ marginBottom: 14 }}>
            <div style={{ flex: 1 }}>
              <div className="alert-title">Local Storage Notice</div>
              <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
                {startupNotice}
              </div>
            </div>
            <button
              type="button"
              className="btn"
              onClick={() => setStartupNotice(null)}
            >
              Dismiss
            </button>
          </div>
        )}
        {tab === "home" && (
          <HomeView
            env={env}
            devices={devices}
            selectedSerial={selectedSerial}
            session={session}
            wireless={wireless}
            busy={busy}
            errorMessage={errorMessage}
            onRefresh={() => void runAction(syncAll)}
            onGoToDevices={() => handleSelectTab("devices")}
            onSelectTransport={(transport) =>
              void runAction(async () => {
                setWireless(await bridgeApi.setSelectedTransport(transport));
              })
            }
            onBeginConnection={(serial) =>
              void runAction(async () => {
                const next = await bridgeApi.beginUsbConnection(serial);
                setSession(next);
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
            onReconnectWireless={() =>
              void runAction(async () => {
                setWireless(await bridgeApi.reconnectWirelessDevice());
                await syncAll();
              })
            }
            onDisconnectWireless={() =>
              void runAction(async () => {
                setWireless(await bridgeApi.disconnectWirelessDevice());
                await syncAll();
              })
            }
          />
        )}

        {tab === "mirror" && (
          <MirrorView
            devices={devices}
            selectedSerial={selectedSerial}
            session={session}
            mirrorEnv={mirrorEnv}
            mirror={mirror}
            config={mirrorConfig}
            busy={busy}
            errorMessage={errorMessage}
            onSelectSerial={setSelectedSerial}
            onChangeConfig={setMirrorConfig}
            onRefresh={() => void runAction(syncAll)}
            onStartMirroring={(serial) =>
              void runAction(async () => {
                const started = await bridgeApi.startMirroring(serial, mirrorConfig);
                setMirror(started);
              })
            }
            onStopMirroring={() =>
              void runAction(async () => {
                const stopped = await bridgeApi.stopMirroring();
                setMirror(stopped);
              })
            }
            onToggleFullscreen={() =>
              void runAction(async () => {
                const updated = await bridgeApi.toggleMirrorFullscreen();
                setMirror(updated);
              })
            }
            onFocusMirrorWindow={() =>
              void runAction(async () => {
                await bridgeApi.focusMirrorWindow();
              })
            }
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
            onDispatchInput={(kind, code, pressed) => {
              void bridgeApi
                .dispatchInputEvent(kind, code, pressed)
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
            onSelectTransport={(transport) =>
              void runAction(async () => {
                setWireless(await bridgeApi.setSelectedTransport(transport));
              })
            }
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
                const next = await bridgeApi.beginUsbConnection(serial);
                setSession(next);
                handleSelectTab("home");
              })
            }
            onBeginDirectConnection={(host, port) =>
              void runAction(async () => {
                const next = await bridgeApi.beginDirectConnection(host, port);
                setSession(next);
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
                setWireless(await bridgeApi.connectWirelessDevice(host, port));
                await syncAll();
              })
            }
            onBootstrapLegacy={(usbSerial, port) =>
              void runAction(async () => {
                setWireless(await bridgeApi.bootstrapLegacyWireless(usbSerial, port));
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
            busy={busy}
            onSave={(next) =>
              void runAction(async () => {
                const saved = await bridgeApi.updateSettings(next);
                setSettings(saved);
                await syncAll();
              })
            }
          />
        )}
      </main>
    </div>
  );
}
export default App;
