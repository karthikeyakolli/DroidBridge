import { useState, type FormEvent } from "react";
import {
  AlertTriangle,
  ArrowRight,
  KeyRound,
  MonitorPlay,
  RefreshCw,
  Smartphone,
  Usb,
  Wifi,
} from "lucide-react";
import type {
  AdbDevice,
  AdbEnvironmentStatus,
  ConnectionSessionInfo,
  KnownDevicePreference,
  WirelessStateInfo,
} from "@droidbridge/shared-types";
import { DeviceStatusPanel } from "./DeviceStatusPanel";
import { GlassButton, GlassInput, GlassSurface, StatusIndicator } from "./ui";

interface HomeViewProps {
  env: AdbEnvironmentStatus | null;
  devices: AdbDevice[];
  selectedSerial: string | null;
  session: ConnectionSessionInfo;
  wireless: WirelessStateInfo;
  knownDevices: KnownDevicePreference[];
  busy: boolean;
  errorMessage: string | null;
  onRefresh: () => void;
  onGoToPlay: () => void;
  onGoToDevices: () => void;
  onGoToDiagnostics: () => void;
  onBeginConnection: (serial: string) => void;
  onSubmitPairingCode: (code: string) => void;
  onRefreshStatus: () => void;
  onPing: () => void;
  onDisconnect: () => void;
  onReconnectKnownWifi: (host: string, port: number) => void;
}

export function isWirelessSerial(serial: string): boolean {
  return (
    serial.includes("_adb-tls-connect._tcp") ||
    (serial.includes(":") &&
      !serial.startsWith("loopback:") &&
      !serial.startsWith("emulator-"))
  );
}

export function HomeView({
  env,
  devices,
  selectedSerial,
  session,
  wireless,
  knownDevices,
  busy,
  errorMessage,
  onRefresh,
  onGoToPlay,
  onGoToDevices,
  onGoToDiagnostics,
  onBeginConnection,
  onSubmitPairingCode,
  onRefreshStatus,
  onPing,
  onDisconnect,
  onReconnectKnownWifi,
}: HomeViewProps) {
  const [pairingCode, setPairingCode] = useState("");

  const handlePairSubmit = (e: FormEvent) => {
    e.preventDefault();
    const cleaned = pairingCode.trim();
    if (!cleaned) return;
    onSubmitPairingCode(cleaned);
    setPairingCode("");
  };

  const connectedDevice = devices.find((d) => d.serial === session.deviceSerial);
  const wifiSavedNotVisible = knownDevices.filter(
    (kd) =>
      kd.preferredTransport === "wifi-adb" &&
      kd.lastHost &&
      kd.lastPort &&
      !devices.some((d) => d.serial === kd.serial),
  );
  const hasReadyDevice = devices.some((d) => d.state === "device");

  return (
    <>
      <div className="page-action-bar">
        <div className="toolbar">
          <StatusIndicator
            tone={devices.length > 0 ? "ok" : "idle"}
            showDot
            label={
              devices.length > 0
                ? `${devices.length} Android phone${devices.length === 1 ? "" : "s"} visible`
                : "Searching for USB or Wi-Fi phones"
            }
          />
        </div>
        <div className="toolbar">
          <GlassButton
            variant="secondary"
            disabled={busy}
            icon={<RefreshCw size={15} />}
            onClick={onRefresh}
          >
            Check for Phones
          </GlassButton>
          <GlassButton
            variant="secondary"
            icon={<Wifi size={15} />}
            onClick={onGoToDevices}
          >
            Pair Over Wi-Fi
          </GlassButton>
        </div>
      </div>

      <section className="phonelink-hero">
        <div>
          <h2 className="hero-title">
            {session.phase === "connected"
              ? `${session.deviceStatus?.model ?? connectedDevice?.model ?? "Your Phone"} is Linked`
              : hasReadyDevice
                ? "Phone Ready to Connect"
                : "Connect Your Android Phone"}
          </h2>
          <p className="hero-sub">
            {session.phase === "connected"
              ? "Your phone screen and game controls are ready whenever you open Play."
              : "Plug in a USB cable (with USB debugging enabled) or pair wirelessly on Devices."}
          </p>
        </div>
        <div className="toolbar">
          {session.phase === "connected" || hasReadyDevice ? (
            <GlassButton
              variant="primary"
              icon={<MonitorPlay size={16} />}
              onClick={onGoToPlay}
            >
              Play Now
            </GlassButton>
          ) : (
            <GlassButton
              variant="primary"
              loading={busy}
              icon={<RefreshCw size={16} />}
              onClick={onRefresh}
            >
              Find My Phone
            </GlassButton>
          )}
        </div>
      </section>

      {env && !env.available && (
        <div className="alert err">
          <div>
            <div className="alert-title">
              <AlertTriangle size={15} />
              <span>Phone connection tools need attention</span>
            </div>
            <div className="alert-body">
              DroidBridge could not find its bundled phone connection helper. Open Settings or
              Advanced Diagnostics to inspect.
            </div>
          </div>
          <GlassButton variant="secondary" onClick={onGoToDiagnostics}>
            Diagnostics
          </GlassButton>
        </div>
      )}

      {(errorMessage || wireless.lastError) && (
        <div className="alert err">
          <div>
            <div className="alert-title">
              <AlertTriangle size={15} />
              <span>Could not finish connecting</span>
            </div>
            <div className="alert-body">{errorMessage ?? wireless.lastError}</div>
          </div>
          <GlassButton variant="secondary" onClick={onGoToDiagnostics}>
            Details
          </GlassButton>
        </div>
      )}

      {(session.phase === "awaiting_pairing" || session.phase === "authenticating") && (
        <GlassSurface as="section" material="floating" padding="large" radius="panel">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                <KeyRound size={16} />
                <span>Enter Phone Pairing Code</span>
              </h2>
              <p className="card-desc">
                Look at DroidBridge Mobile on your phone and enter the 6-digit code shown there.
              </p>
            </div>
            <StatusIndicator
              tone="warn"
              label={
                session.remainingAuthAttempts !== null
                  ? `${session.remainingAuthAttempts} tries left`
                  : "Temporary PIN"
              }
            />
          </div>

          <form
            onSubmit={handlePairSubmit}
            style={{ display: "flex", gap: 12, alignItems: "flex-end", flexWrap: "wrap" }}
          >
            <div style={{ flex: "1 1 220px", maxWidth: 260 }}>
              <GlassInput
                id="pairing-code-input"
                label="6-digit pairing code"
                mono
                type="text"
                inputMode="numeric"
                maxLength={6}
                placeholder="000000"
                value={pairingCode}
                onChange={(e) => setPairingCode(e.target.value.replace(/\D/g, ""))}
                autoFocus
              />
            </div>
            <GlassButton
              type="submit"
              variant="primary"
              disabled={busy || pairingCode.trim().length < 4}
              icon={<ArrowRight size={15} />}
            >
              Link Phone
            </GlassButton>
            <GlassButton variant="secondary" disabled={busy} onClick={onDisconnect}>
              Cancel
            </GlassButton>
          </form>
        </GlassSurface>
      )}

      {session.phase === "connected" && (
        <DeviceStatusPanel
          session={session}
          busy={busy}
          onRefreshStatus={onRefreshStatus}
          onPing={onPing}
          onDisconnect={onDisconnect}
        />
      )}

      <GlassSurface as="section" material="regular" padding="standard" radius="standard">
        <div className="card-header">
          <div>
            <h2 className="card-title">Your Android Phones</h2>
            <p className="card-desc">
              Click Connect — DroidBridge automatically sets up, opens the phone app, and links safely.
            </p>
          </div>
          <StatusIndicator
            mono
            label={`${devices.length + wifiSavedNotVisible.length} known`}
          />
        </div>

        {devices.length === 0 && wifiSavedNotVisible.length === 0 ? (
          <div className="empty-state">
            <Smartphone size={26} style={{ marginBottom: 10, opacity: 0.72 }} />
            <div style={{ fontWeight: 600, fontSize: 14, color: "var(--text-primary)" }}>
              No phone detected yet
            </div>
            <div style={{ marginTop: 6, fontSize: 12.5, lineHeight: 1.6 }}>
              1. Plug your Android phone in via USB (with USB debugging turned on).<br />
              2. Tap <strong>Allow</strong> on the phone prompt when it pops up.<br />
              3. Or choose <strong>Pair Over Wi-Fi</strong> for wireless setup.
            </div>
          </div>
        ) : (
          <div className="device-list">
            {devices.map((device) => {
              const isConnected =
                session.phase === "connected" && session.deviceSerial === device.serial;
              const isSelected = device.serial === selectedSerial;
              const isWifi = isWirelessSerial(device.serial);
              const needsApproval = device.state === "unauthorized";
              const isReady = device.state === "device";

              return (
                <div
                  key={device.serial}
                  className={`phonelink-device-card ${isConnected ? "connected" : ""} ${
                    isSelected ? "selected" : ""
                  }`}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                    <div className="device-icon-tile" aria-hidden="true">
                      <Smartphone size={18} />
                    </div>
                    <div>
                      <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                        <strong style={{ fontSize: 14.5 }}>
                          {device.model ?? "Android Phone"}
                        </strong>
                        <StatusIndicator
                          icon={isWifi ? <Wifi size={11} /> : <Usb size={11} />}
                          label={isWifi ? "Wi-Fi" : "USB"}
                        />
                        {isConnected ? (
                          <StatusIndicator tone="ok" label="Connected" />
                        ) : isReady ? (
                          <StatusIndicator tone="ok" label="Available" />
                        ) : needsApproval ? (
                          <StatusIndicator tone="warn" label="Needs Phone Approval" />
                        ) : (
                          <StatusIndicator tone="err" label="Offline" />
                        )}
                      </div>
                      <div style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 3 }}>
                        {needsApproval
                          ? "Unlock your phone and tap Allow on the debugging popup."
                          : isConnected
                            ? "Ready to mirror and play"
                            : isReady
                              ? device.companionInstalled
                                ? "Companion app ready"
                                : "Will set up companion automatically on Connect"
                              : "Reconnect USB cable or Wi-Fi network"}
                      </div>
                    </div>
                  </div>

                  <div className="toolbar">
                    {isConnected ? (
                      <>
                        <GlassButton
                          variant="primary"
                          icon={<MonitorPlay size={15} />}
                          onClick={onGoToPlay}
                        >
                          Play
                        </GlassButton>
                        <GlassButton
                          variant="danger"
                          disabled={busy}
                          onClick={onDisconnect}
                        >
                          Disconnect
                        </GlassButton>
                      </>
                    ) : (
                      <GlassButton
                        variant="primary"
                        disabled={busy || !isReady || session.phase === "awaiting_pairing"}
                        onClick={() => onBeginConnection(device.serial)}
                      >
                        {busy ? "Connecting..." : "Connect Phone"}
                      </GlassButton>
                    )}
                  </div>
                </div>
              );
            })}

            {wifiSavedNotVisible.map((kd) => (
              <div key={kd.serial} className="phonelink-device-card">
                <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                  <div className="device-icon-tile" aria-hidden="true">
                    <Wifi size={18} />
                  </div>
                  <div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <strong style={{ fontSize: 14.5 }}>{kd.label}</strong>
                      <StatusIndicator label="Saved Wi-Fi" />
                    </div>
                    <div style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 3 }}>
                      Previously paired wireless phone — click Reconnect when on the same Wi-Fi.
                    </div>
                  </div>
                </div>
                <GlassButton
                  variant="secondary"
                  disabled={busy}
                  onClick={() =>
                    kd.lastHost &&
                    kd.lastPort &&
                    onReconnectKnownWifi(kd.lastHost, kd.lastPort)
                  }
                >
                  Reconnect Wi-Fi
                </GlassButton>
              </div>
            ))}
          </div>
        )}
      </GlassSurface>
    </>
  );
}
