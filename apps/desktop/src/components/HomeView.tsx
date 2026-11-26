import { useState, type FormEvent } from "react";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  KeyRound,
  RefreshCw,
  Smartphone,
  Terminal,
  Usb,
  Wifi,
} from "lucide-react";
import type {
  AdbDevice,
  AdbEnvironmentStatus,
  ConnectionSessionInfo,
  WirelessStateInfo,
} from "@droidbridge/shared-types";
import { DeviceStatusPanel } from "./DeviceStatusPanel";

interface HomeViewProps {
  env: AdbEnvironmentStatus | null;
  devices: AdbDevice[];
  selectedSerial: string | null;
  session: ConnectionSessionInfo;
  wireless: WirelessStateInfo;
  busy: boolean;
  errorMessage: string | null;
  onRefresh: () => void;
  onGoToDevices: () => void;
  onSelectTransport: (transport: "usb" | "wifi") => void;
  onBeginConnection: (serial: string) => void;
  onSubmitPairingCode: (code: string) => void;
  onRefreshStatus: () => void;
  onPing: () => void;
  onDisconnect: () => void;
  onReconnectWireless: () => void;
  onDisconnectWireless: () => void;
}

function formatWirelessPhase(phase: WirelessStateInfo["phase"]): {
  label: string;
  tone: "ok" | "warn" | "err" | "";
} {
  switch (phase) {
    case "connected":
      return { label: "Connected", tone: "ok" };
    case "discovering":
      return { label: "Discovering", tone: "warn" };
    case "pairing_required":
      return { label: "Pairing Required", tone: "warn" };
    case "pairing":
      return { label: "Pairing", tone: "warn" };
    case "connecting":
      return { label: "Connecting", tone: "warn" };
    case "reconnecting":
      return { label: "Reconnecting", tone: "warn" };
    case "authorization_required":
      return { label: "Authorization Required", tone: "err" };
    case "connection_failed":
      return { label: "Connection Failed", tone: "err" };
    default:
      return { label: "Disconnected", tone: "" };
  }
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
  busy,
  errorMessage,
  onRefresh,
  onGoToDevices,
  onSelectTransport,
  onBeginConnection,
  onSubmitPairingCode,
  onRefreshStatus,
  onPing,
  onDisconnect,
  onReconnectWireless,
  onDisconnectWireless,
}: HomeViewProps) {
  const [pairingCode, setPairingCode] = useState("");

  const activeDevice =
    devices.find((d) => d.serial === (session.deviceSerial ?? selectedSerial)) ??
    devices.find((d) =>
      wireless.selectedTransport === "wifi"
        ? isWirelessSerial(d.serial) && d.state === "device"
        : !isWirelessSerial(d.serial) && d.state === "device",
    ) ??
    devices.find((d) => d.state === "device") ??
    devices[0] ??
    null;

  const wirelessBadge = formatWirelessPhase(wireless.phase);

  const handlePairSubmit = (e: FormEvent) => {
    e.preventDefault();
    const cleaned = pairingCode.trim();
    if (!cleaned) return;
    onSubmitPairingCode(cleaned);
    setPairingCode("");
  };

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Device Link</h1>
          <p className="page-subtitle">
            Establish an authenticated USB or Wireless ADB session with DroidBridge
            Mobile.
          </p>
        </div>
        <div className="toolbar">
          <div className="segmented">
            <button
              type="button"
              className={`btn ${wireless.selectedTransport === "usb" ? "btn-primary" : ""}`}
              disabled={busy}
              onClick={() => onSelectTransport("usb")}
            >
              <Usb size={13} />
              <span>USB</span>
            </button>
            <button
              type="button"
              className={`btn ${wireless.selectedTransport === "wifi" ? "btn-primary" : ""}`}
              disabled={busy}
              onClick={() => onSelectTransport("wifi")}
            >
              <Wifi size={13} />
              <span>Wi-Fi</span>
            </button>
          </div>
          <button type="button" className="btn" disabled={busy} onClick={onRefresh}>
            <RefreshCw size={14} />
            <span>Scan Devices</span>
          </button>
          <button type="button" className="btn" onClick={onGoToDevices}>
            <Smartphone size={14} />
            <span>Manage Devices</span>
          </button>
        </div>
      </header>

      {env && !env.available && (
        <div className="alert err">
          <div>
            <div className="alert-title">
              <AlertTriangle
                size={14}
                style={{ verticalAlign: "-2px", marginRight: 6 }}
              />
              ADB executable not found
            </div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              {env.error ??
                "Android Debug Bridge (adb.exe) is required for USB and wireless discovery."}
            </div>
            <ul className="alert-list">
              {env.installGuidance.map((line, i) => (
                <li key={i}>{line}</li>
              ))}
            </ul>
          </div>
        </div>
      )}

      {(errorMessage || wireless.lastError) && (
        <div className="alert err">
          <div>
            <div className="alert-title">Connection Notice</div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              {errorMessage ?? wireless.lastError}
            </div>
            {wireless.troubleshootingHint && (
              <div style={{ color: "var(--text-muted)", fontSize: 12, marginTop: 4 }}>
                {wireless.troubleshootingHint}
              </div>
            )}
          </div>
        </div>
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

      {(session.phase === "awaiting_pairing" ||
        session.phase === "authenticating") && (
        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                <KeyRound
                  size={15}
                  style={{ verticalAlign: "-2px", marginRight: 6 }}
                />
                Enter Companion Pairing Code
              </h2>
              <p className="card-desc">
                Read the 6-digit temporary pairing code displayed in DroidBridge Mobile
                on your phone.
              </p>
            </div>
            <span className="badge warn">
              {session.remainingAuthAttempts !== null
                ? `${session.remainingAuthAttempts} attempts left`
                : "Ephemeral session"}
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
              <span>Authenticate</span>
              <ArrowRight size={14} />
            </button>
            <button
              type="button"
              className="btn"
              disabled={busy}
              onClick={onDisconnect}
            >
              Cancel
            </button>
          </form>
        </section>
      )}

      <div className="grid-2">
        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                {wireless.selectedTransport === "wifi"
                  ? "Wireless ADB Readiness"
                  : "USB Readiness"}
              </h2>
              <p className="card-desc">Authoritative ADB toolchain and active device</p>
            </div>
            {wireless.selectedTransport === "wifi" ? (
              <span className={`badge ${wirelessBadge.tone}`}>{wirelessBadge.label}</span>
            ) : env?.available ? (
              <span className="badge ok">
                <CheckCircle2 size={12} />
                ADB Ready
              </span>
            ) : (
              <span className="badge err">ADB Missing</span>
            )}
          </div>

          <div className="kv-grid">
            <div className="kv-item">
              <div className="kv-label">Authoritative ADB</div>
              <div className="kv-value mono" style={{ fontSize: 11 }}>
                {env?.executablePath ?? "Not detected"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">
                {wireless.selectedTransport === "wifi" ? "Wireless Endpoint" : "Detected Devices"}
              </div>
              <div className="kv-value mono">
                {wireless.selectedTransport === "wifi"
                  ? wireless.activeSerial ?? "Not connected"
                  : devices.length}
              </div>
            </div>
          </div>

          {wireless.selectedTransport === "wifi" &&
            (wireless.activeHost || wireless.phase === "connection_failed" || wireless.phase === "authorization_required") && (
              <div className="toolbar" style={{ marginTop: 12 }}>
                {wireless.activeHost && (
                  <button
                    type="button"
                    className="btn"
                    disabled={busy}
                    onClick={onReconnectWireless}
                  >
                    <RefreshCw size={13} />
                    <span>Reconnect Wireless</span>
                  </button>
                )}
                {wireless.phase === "connected" && (
                  <button
                    type="button"
                    className="btn btn-danger"
                    disabled={busy}
                    onClick={onDisconnectWireless}
                  >
                    <span>Disconnect Wireless</span>
                  </button>
                )}
                <button type="button" className="btn" onClick={onGoToDevices}>
                  <span>Wireless Setup</span>
                </button>
              </div>
            )}

          {activeDevice ? (
            <div
              style={{
                marginTop: 14,
                paddingTop: 14,
                borderTop: "1px solid var(--border-subtle)",
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 12,
              }}
            >
              <div>
                <div style={{ fontWeight: 600 }}>
                  {activeDevice.model ?? activeDevice.serial}{" "}
                  <span className="badge" style={{ marginLeft: 6 }}>
                    {isWirelessSerial(activeDevice.serial) ? "Wi-Fi" : "USB"}
                  </span>
                </div>
                <div className="mono" style={{ fontSize: 11, color: "var(--text-muted)" }}>
                  {activeDevice.serial} · state: {activeDevice.state}
                </div>
                {activeDevice.state === "unauthorized" && (
                  <div style={{ marginTop: 4, fontSize: 12, color: "var(--status-warn)" }}>
                    Unlock your phone and accept the &ldquo;Allow USB/Wireless debugging?&rdquo; dialog.
                  </div>
                )}
                {activeDevice.state === "offline" && (
                  <div style={{ marginTop: 4, fontSize: 12, color: "var(--status-err)" }}>
                    Device is offline. Reconnect the USB cable or verify Wi-Fi Wireless Debugging.
                  </div>
                )}
              </div>
              <button
                type="button"
                className="btn btn-primary"
                disabled={
                  busy ||
                  activeDevice.state !== "device" ||
                  session.phase === "connected" ||
                  session.phase === "awaiting_pairing"
                }
                onClick={() => onBeginConnection(activeDevice.serial)}
              >
                <span>
                  {isWirelessSerial(activeDevice.serial)
                    ? "Connect Companion (Wi-Fi)"
                    : "Connect USB"}
                </span>
              </button>
            </div>
          ) : (
            <div className="empty-state" style={{ marginTop: 14 }}>
              No Android device detected. Connect via USB or open{" "}
              <strong>Devices</strong> to pair over Wi-Fi (Android 11+).
            </div>
          )}
        </section>

        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                <Terminal
                  size={15}
                  style={{ verticalAlign: "-2px", marginRight: 6 }}
                />
                {wireless.selectedTransport === "wifi"
                  ? "Phase 4 Wireless Workflow"
                  : "Phase 1 USB Connection Flow"}
              </h2>
              <p className="card-desc">
                {wireless.selectedTransport === "wifi"
                  ? "Android 11+ Wireless Debugging (companion stays loopback-only)"
                  : "Step-by-step USB Device Link sequence"}
              </p>
            </div>
          </div>
          {wireless.selectedTransport === "wifi" ? (
            <ol className="steps-list">
              <li>Connect your Android 11+ phone and Windows PC to the same Wi-Fi network.</li>
              <li>
                Open <strong>Developer Options -&gt; Wireless Debugging</strong> on Android and
                tap <strong>Pair device with pairing code</strong>.
              </li>
              <li>
                In <strong>Devices</strong>, scan mDNS or enter the pairing IP/port and 6-digit
                code to pair, then connect to the main Wireless Debugging IP/port.
              </li>
              <li>
                Open <strong>DroidBridge Mobile</strong>, tap{" "}
                <strong>Start Companion Session</strong>, and click{" "}
                <strong>Connect Companion (Wi-Fi)</strong>.
              </li>
              <li>
                Mirroring and Controls automatically target the active wireless ADB device.
              </li>
            </ol>
          ) : (
            <ol className="steps-list">
              <li>Enable Developer Options and USB Debugging on your Android device.</li>
              <li>Accept the RSA USB debugging authorization prompt on the phone.</li>
              <li>
                Install and launch <strong>DroidBridge Mobile</strong> from the Devices
                page if not already installed.
              </li>
              <li>
                Tap <strong>Start Companion Session</strong> on Android to bind{" "}
                <span className="mono">127.0.0.1:38271</span>.
              </li>
              <li>
                Click <strong>Connect USB</strong> and enter the 6-digit ephemeral
                pairing code.
              </li>
            </ol>
          )}
        </section>
      </div>
    </>
  );
}
