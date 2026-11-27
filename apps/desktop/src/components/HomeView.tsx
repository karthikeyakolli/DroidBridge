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

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Home</h1>
          <p className="page-subtitle">
            Connect your Android phone over USB or Wi-Fi to mirror the screen and play with PC controls.
          </p>
        </div>
        <div className="toolbar">
          <button type="button" className="btn" disabled={busy} onClick={onRefresh}>
            <RefreshCw size={14} />
            <span>Check for Phones</span>
          </button>
          <button type="button" className="btn" onClick={onGoToDevices}>
            <Wifi size={14} />
            <span>Pair Over Wi-Fi</span>
          </button>
        </div>
      </header>

      <section className="phonelink-hero">
        <div>
          <div style={{ fontSize: 16, fontWeight: 600 }}>
            {session.phase === "connected"
              ? `${session.deviceStatus?.model ?? connectedDevice?.model ?? "Your Phone"} is Linked`
              : devices.some((d) => d.state === "device")
                ? "Phone Ready to Connect"
                : "Connect Your Android Phone"}
          </div>
          <div style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 4 }}>
            {session.phase === "connected"
              ? "Your phone screen and game controls are ready whenever you open Play."
              : "Plug in a USB cable (with USB debugging enabled) or pair over Wi-Fi on Devices."}
          </div>
        </div>
        <div className="toolbar">
          {session.phase === "connected" || devices.some((d) => d.state === "device") ? (
            <button type="button" className="btn btn-primary" onClick={onGoToPlay}>
              <MonitorPlay size={14} />
              <span>Open Play Screen</span>
            </button>
          ) : (
            <button type="button" className="btn btn-primary" disabled={busy} onClick={onRefresh}>
              <RefreshCw size={14} />
              <span>Find My Phone</span>
            </button>
          )}
        </div>
      </section>

      {env && !env.available && (
        <div className="alert err">
          <div>
            <div className="alert-title">
              <AlertTriangle size={14} style={{ verticalAlign: "-2px", marginRight: 6 }} />
              Phone connection tools need attention
            </div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              DroidBridge could not find the bundled Android connection helper. Check Settings or Advanced Diagnostics.
            </div>
          </div>
          <button type="button" className="btn" onClick={onGoToDiagnostics}>
            Diagnostics
          </button>
        </div>
      )}

      {(errorMessage || wireless.lastError) && (
        <div className="alert err">
          <div>
            <div className="alert-title">Could not finish connecting</div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              {errorMessage ?? wireless.lastError}
            </div>
          </div>
          <button type="button" className="btn" onClick={onGoToDiagnostics}>
            Details
          </button>
        </div>
      )}

      {(session.phase === "awaiting_pairing" || session.phase === "authenticating") && (
        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                <KeyRound size={15} style={{ verticalAlign: "-2px", marginRight: 6 }} />
                Enter Phone Pairing Code
              </h2>
              <p className="card-desc">
                Look at DroidBridge Mobile on your phone and enter the 6-digit code shown there.
              </p>
            </div>
            <span className="badge warn">
              {session.remainingAuthAttempts !== null
                ? `${session.remainingAuthAttempts} tries left`
                : "Temporary PIN"}
            </span>
          </div>

          <form
            onSubmit={handlePairSubmit}
            style={{ display: "flex", gap: 10, alignItems: "flex-end" }}
          >
            <div className="field-group" style={{ flex: 1, maxWidth: 240 }}>
              <label className="field-label" htmlFor="pairing-code-input">
                6-digit pairing code
              </label>
              <input
                id="pairing-code-input"
                className="input mono"
                type="text"
                inputMode="numeric"
                maxLength={6}
                placeholder="000000"
                value={pairingCode}
                onChange={(e) => setPairingCode(e.target.value.replace(/\D/g, ""))}
                autoFocus
              />
            </div>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={busy || pairingCode.trim().length < 4}
            >
              <span>Link Phone</span>
              <ArrowRight size={14} />
            </button>
            <button type="button" className="btn" disabled={busy} onClick={onDisconnect}>
              Cancel
            </button>
          </form>
        </section>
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

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">Your Android Phones</h2>
            <p className="card-desc">
              Click Connect — DroidBridge automatically installs, opens the phone app, and links safely.
            </p>
          </div>
          <span className="badge">{devices.length + wifiSavedNotVisible.length} known</span>
        </div>

        {devices.length === 0 && wifiSavedNotVisible.length === 0 ? (
          <div className="empty-state">
            <Smartphone size={24} style={{ marginBottom: 8, opacity: 0.7 }} />
            <div style={{ fontWeight: 600, color: "var(--text-primary)" }}>
              No phone detected yet
            </div>
            <div style={{ marginTop: 6, fontSize: 12 }}>
              1. Plug your Android phone in via USB (with USB debugging turned on).<br />
              2. Tap <strong>Allow</strong> on the phone prompt when it pops up.<br />
              3. Or open <strong>Pair Over Wi-Fi</strong> for wireless setup.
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
                  className={`phonelink-device-card ${isConnected ? "connected" : ""} ${isSelected ? "selected" : ""}`}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                    <div className="brand-mark" style={{ background: "var(--bg-surface)" }}>
                      <Smartphone size={16} />
                    </div>
                    <div>
                      <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                        <strong style={{ fontSize: 14 }}>
                          {device.model ?? "Android Phone"}
                        </strong>
                        <span className="badge">
                          {isWifi ? <Wifi size={11} /> : <Usb size={11} />}
                          {isWifi ? "Wi-Fi" : "USB"}
                        </span>
                        {isConnected ? (
                          <span className="badge ok">Connected</span>
                        ) : isReady ? (
                          <span className="badge ok">Available</span>
                        ) : needsApproval ? (
                          <span className="badge warn">Needs Phone Approval</span>
                        ) : (
                          <span className="badge err">Offline</span>
                        )}
                      </div>
                      <div style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 2 }}>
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
                        <button type="button" className="btn btn-primary" onClick={onGoToPlay}>
                          <MonitorPlay size={14} />
                          <span>Play</span>
                        </button>
                        <button
                          type="button"
                          className="btn btn-danger"
                          disabled={busy}
                          onClick={onDisconnect}
                        >
                          Disconnect
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        className="btn btn-primary"
                        disabled={busy || !isReady || session.phase === "awaiting_pairing"}
                        onClick={() => onBeginConnection(device.serial)}
                      >
                        {busy ? "Connecting..." : "Connect"}
                      </button>
                    )}
                  </div>
                </div>
              );
            })}

            {wifiSavedNotVisible.map((kd) => (
              <div key={kd.serial} className="phonelink-device-card">
                <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                  <div className="brand-mark" style={{ background: "var(--bg-surface)" }}>
                    <Wifi size={16} />
                  </div>
                  <div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <strong style={{ fontSize: 14 }}>{kd.label}</strong>
                      <span className="badge">Saved Wi-Fi</span>
                    </div>
                    <div style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 2 }}>
                      Previously paired wireless phone — tap Reconnect when on the same Wi-Fi.
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() =>
                    kd.lastHost &&
                    kd.lastPort &&
                    onReconnectKnownWifi(kd.lastHost, kd.lastPort)
                  }
                >
                  Reconnect Wi-Fi
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </>
  );
}
