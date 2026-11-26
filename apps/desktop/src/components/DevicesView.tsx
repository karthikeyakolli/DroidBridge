import { useState } from "react";
import {
  Download,
  Play,
  RefreshCw,
  ShieldAlert,
  Smartphone,
  TerminalSquare,
  Trash2,
  Unplug,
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
import { isWirelessSerial } from "./HomeView";

interface DevicesViewProps {
  env: AdbEnvironmentStatus | null;
  devices: AdbDevice[];
  selectedSerial: string | null;
  session: ConnectionSessionInfo;
  wireless: WirelessStateInfo;
  knownDevices: KnownDevicePreference[];
  busy: boolean;
  onSelectSerial: (serial: string) => void;
  onSelectTransport: (transport: "usb" | "wifi") => void;
  onRefresh: () => void;
  onInstallCompanion: (serial: string) => void;
  onLaunchCompanion: (serial: string) => void;
  onBeginConnection: (serial: string) => void;
  onBeginDirectConnection: (host: string, port: number) => void;
  onDisconnect: () => void;
  onDiscoverMdns: () => void;
  onPairWireless: (host: string, port: number, code: string) => void;
  onConnectWireless: (host: string, port: number) => void;
  onBootstrapLegacy: (usbSerial: string, port: number) => void;
  onDisconnectWireless: () => void;
  onReconnectWireless: (host?: string, port?: number) => void;
  onForgetKnownDevice: (serial: string) => void;
}

export function DevicesView({
  env,
  devices,
  selectedSerial,
  session,
  wireless,
  knownDevices,
  busy,
  onSelectSerial,
  onSelectTransport,
  onRefresh,
  onInstallCompanion,
  onLaunchCompanion,
  onBeginConnection,
  onBeginDirectConnection,
  onDisconnect,
  onDiscoverMdns,
  onPairWireless,
  onConnectWireless,
  onBootstrapLegacy,
  onDisconnectWireless,
  onReconnectWireless,
  onForgetKnownDevice,
}: DevicesViewProps) {
  const [directPort, setDirectPort] = useState("38271");
  const [pairHost, setPairHost] = useState("");
  const [pairPort, setPairPort] = useState("");
  const [pairCode, setPairCode] = useState("");
  const [connHost, setConnHost] = useState(wireless.activeHost ?? "");
  const [connPort, setConnPort] = useState(
    wireless.activePort ? String(wireless.activePort) : "",
  );
  const [legacyPort, setLegacyPort] = useState("5555");

  const usbDevices = devices.filter(
    (d) => !isWirelessSerial(d.serial) && d.state === "device",
  );

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Android Devices</h1>
          <p className="page-subtitle">
            Manage USB and Wireless ADB connections, companion installation, and
            saved non-sensitive endpoints.
          </p>
        </div>
        <div className="toolbar">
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
            <span>Wireless (Wi-Fi)</span>
          </button>
          <button type="button" className="btn" disabled={busy} onClick={onRefresh}>
            <RefreshCw size={14} />
            <span>Refresh ADB</span>
          </button>
        </div>
      </header>

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">ADB Device Discovery (USB &amp; Wireless)</h2>
            <p className="card-desc">
              {env?.bundledApkExists
                ? `Companion APK ready: ${env.bundledApkPath}`
                : "Build or configure the companion APK path in Settings to enable one-click installation."}
            </p>
          </div>
          <span className="badge">{devices.length} found</span>
        </div>

        {devices.length === 0 ? (
          <div className="empty-state">
            <Smartphone size={22} style={{ marginBottom: 8, opacity: 0.7 }} />
            <div style={{ fontWeight: 600, color: "var(--text-primary)" }}>
              No devices currently reported by ADB
            </div>
            <div style={{ marginTop: 4, fontSize: 12 }}>
              Connect an Android phone over USB or pair &amp; connect over Wi-Fi below.
            </div>
          </div>
        ) : (
          <div className="device-list">
            {devices.map((device) => {
              const isSelected = device.serial === selectedSerial;
              const isConnected =
                session.phase === "connected" && session.deviceSerial === device.serial;
              const isAuthorized = device.state === "device";
              const isWifi = isWirelessSerial(device.serial);

              return (
                <div
                  key={device.serial}
                  className={`device-card ${isSelected ? "selected" : ""}`}
                  onClick={() => onSelectSerial(device.serial)}
                >
                  <div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <strong>{device.model ?? "Android Device"}</strong>
                      <span className="badge">{isWifi ? "Wi-Fi ADB" : "USB"}</span>
                      {isAuthorized ? (
                        <span className="badge ok">Authorized</span>
                      ) : device.state === "unauthorized" ? (
                        <span className="badge warn">
                          <ShieldAlert size={11} />
                          Unauthorized
                        </span>
                      ) : (
                        <span className="badge err">{device.state}</span>
                      )}
                      {device.companionInstalled ? (
                        <span className="badge ok">
                          Companion {device.companionVersion ?? "Installed"}
                        </span>
                      ) : isAuthorized ? (
                        <span className="badge warn">Companion Not Installed</span>
                      ) : null}
                    </div>
                    <div className="device-meta">
                      <span className="mono">Serial: {device.serial}</span>
                      {device.product && <span>Product: {device.product}</span>}
                      {device.transportId && (
                        <span className="mono">Transport #{device.transportId}</span>
                      )}
                    </div>
                    {device.state === "unauthorized" && (
                      <div
                        style={{
                          marginTop: 6,
                          fontSize: 12,
                          color: "var(--status-warn)",
                        }}
                      >
                        Unlock your phone and accept the &ldquo;Allow debugging?&rdquo; dialog.
                      </div>
                    )}
                  </div>

                  <div className="toolbar" onClick={(e) => e.stopPropagation()}>
                    <button
                      type="button"
                      className="btn"
                      disabled={busy || !isAuthorized || !env?.bundledApkExists}
                      onClick={() => onInstallCompanion(device.serial)}
                    >
                      <Download size={13} />
                      <span>{device.companionInstalled ? "Reinstall" : "Install"}</span>
                    </button>
                    <button
                      type="button"
                      className="btn"
                      disabled={busy || !isAuthorized || !device.companionInstalled}
                      onClick={() => onLaunchCompanion(device.serial)}
                    >
                      <Play size={13} />
                      <span>Launch</span>
                    </button>
                    {isConnected ? (
                      <button
                        type="button"
                        className="btn btn-danger"
                        disabled={busy}
                        onClick={onDisconnect}
                      >
                        <Unplug size={13} />
                        <span>Disconnect</span>
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="btn btn-primary"
                        disabled={busy || !isAuthorized}
                        onClick={() => onBeginConnection(device.serial)}
                      >
                        <span>Connect Companion</span>
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      <div className="grid-2">
        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                <Wifi size={15} style={{ verticalAlign: "-2px", marginRight: 6 }} />
                Android 11+ Wireless Debugging
              </h2>
              <p className="card-desc">
                Pair using the pairing endpoint, then connect using the Wireless
                Debugging IP and port.
              </p>
            </div>
            <button
              type="button"
              className="btn"
              disabled={busy}
              onClick={onDiscoverMdns}
            >
              <RefreshCw size={13} />
              <span>Scan Wi-Fi (mDNS)</span>
            </button>
          </div>

          {wireless.mdnsMessage && (
            <div style={{ fontSize: 12, color: "var(--text-secondary)", marginBottom: 10 }}>
              mDNS: <span className="mono">{wireless.mdnsMessage}</span>
            </div>
          )}

          {wireless.discoveredServices.length > 0 && (
            <div className="device-list" style={{ marginBottom: 12 }}>
              {wireless.discoveredServices.map((svc) => (
                <div key={`${svc.instanceName}-${svc.address}`} className="device-card">
                  <div>
                    <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                      <strong>{svc.instanceName}</strong>
                      <span className={`badge ${svc.isPairingService ? "warn" : "ok"}`}>
                        {svc.isPairingService ? "Pairing Endpoint" : "Connect Endpoint"}
                      </span>
                    </div>
                    <div className="device-meta mono">
                      {svc.address} ({svc.serviceType})
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => {
                      if (svc.isPairingService) {
                        setPairHost(svc.host);
                        setPairPort(String(svc.port));
                      } else {
                        setConnHost(svc.host);
                        setConnPort(String(svc.port));
                      }
                    }}
                  >
                    {svc.isPairingService ? "Use for Pairing" : "Use for Connect"}
                  </button>
                </div>
              ))}
            </div>
          )}

          <div className="field-stack">
            <div style={{ fontWeight: 600, fontSize: 12 }}>
              Step 1 · Pair Device (Android 11+ Developer Options -&gt; Pair with pairing code)
            </div>
            <div className="grid-3">
              <input
                className="input mono"
                placeholder="Pairing IP (192.168.x.x)"
                value={pairHost}
                onChange={(e) => setPairHost(e.target.value)}
              />
              <input
                className="input mono"
                type="number"
                placeholder="Pairing Port"
                value={pairPort}
                onChange={(e) => setPairPort(e.target.value)}
              />
              <input
                className="input mono"
                type="password"
                maxLength={6}
                placeholder="6-digit Code"
                value={pairCode}
                onChange={(e) => setPairCode(e.target.value.replace(/\D/g, ""))}
              />
            </div>
            <div>
              <button
                type="button"
                className="btn"
                disabled={busy || !pairHost.trim() || !pairPort || pairCode.length !== 6}
                onClick={() => {
                  onPairWireless(pairHost.trim(), Number(pairPort), pairCode);
                  setPairCode("");
                }}
              >
                <span>Pair Device</span>
              </button>
            </div>

            <div
              style={{
                fontWeight: 600,
                fontSize: 12,
                paddingTop: 10,
                borderTop: "1px solid var(--border-subtle)",
              }}
            >
              Step 2 · Connect Wireless ADB (Manual IP &amp; Connection Port)
            </div>
            <div className="grid-2">
              <input
                className="input mono"
                placeholder="Device IP (192.168.x.x)"
                value={connHost}
                onChange={(e) => setConnHost(e.target.value)}
              />
              <input
                className="input mono"
                type="number"
                placeholder="Connection Port"
                value={connPort}
                onChange={(e) => setConnPort(e.target.value)}
              />
            </div>
            <div className="toolbar">
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy || !connHost.trim() || !connPort}
                onClick={() => onConnectWireless(connHost.trim(), Number(connPort))}
              >
                <span>Connect Wireless</span>
              </button>
              {wireless.activeHost && (
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => onReconnectWireless()}
                >
                  <span>Reconnect</span>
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
            </div>
          </div>
        </section>

        <div className="mirror-sidebar-panel">
          <section className="card">
            <div className="card-header">
              <div>
                <h2 className="card-title">Saved Wireless Endpoints</h2>
                <p className="card-desc">
                  Non-sensitive IP/port history in SQLite (no pairing codes stored).
                </p>
              </div>
            </div>
            {knownDevices.length === 0 ? (
              <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                No saved wireless endpoints yet.
              </div>
            ) : (
              <div className="device-list">
                {knownDevices.map((kd) => (
                  <div key={kd.serial} className="device-card">
                    <div>
                      <div style={{ fontWeight: 600 }}>{kd.label}</div>
                      <div className="mono" style={{ fontSize: 11, color: "var(--text-muted)" }}>
                        {kd.serial}
                      </div>
                    </div>
                    <div className="toolbar">
                      {kd.lastHost && kd.lastPort && (
                        <button
                          type="button"
                          className="btn"
                          disabled={busy}
                          onClick={() => {
                            setConnHost(kd.lastHost ?? "");
                            setConnPort(String(kd.lastPort ?? ""));
                            onConnectWireless(kd.lastHost!, kd.lastPort!);
                          }}
                        >
                          Connect
                        </button>
                      )}
                      <button
                        type="button"
                        className="btn btn-danger"
                        disabled={busy}
                        onClick={() => onForgetKnownDevice(kd.serial)}
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          <section className="card">
            <div className="card-header">
              <div>
                <h2 className="card-title">Android 10 &amp; Older (Legacy USB Bootstrap)</h2>
                <p className="card-desc">
                  Requires an authorized USB cable first (`adb tcpip`). Restores USB
                  mode on disconnect when cable is attached.
                </p>
              </div>
              <span className="badge warn">Optional Legacy</span>
            </div>
            <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
              <input
                className="input mono"
                style={{ width: 90 }}
                type="number"
                value={legacyPort}
                onChange={(e) => setLegacyPort(e.target.value)}
              />
              <button
                type="button"
                className="btn"
                disabled={busy || usbDevices.length === 0}
                onClick={() =>
                  usbDevices[0] &&
                  onBootstrapLegacy(usbDevices[0].serial, Number(legacyPort) || 5555)
                }
              >
                {usbDevices[0]
                  ? `Enable TCP/IP on ${usbDevices[0].model ?? usbDevices[0].serial}`
                  : "Connect USB Device First"}
              </button>
            </div>
          </section>
        </div>
      </div>

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">
              <TerminalSquare
                size={15}
                style={{ verticalAlign: "-2px", marginRight: 6 }}
              />
              Local Companion Loopback (Test Mode)
            </h2>
            <p className="card-desc">
              Connect directly to a running local mock companion TCP server on{" "}
              <span className="mono">127.0.0.1</span> when a physical phone is
              unavailable.
            </p>
          </div>
          <span className="badge">TCP NDJSON</span>
        </div>

        <div style={{ display: "flex", alignItems: "flex-end", gap: 10 }}>
          <div className="field-group" style={{ width: 160 }}>
            <label className="field-label" htmlFor="loopback-port">
              Local TCP Port
            </label>
            <input
              id="loopback-port"
              className="input mono"
              type="number"
              min={1024}
              max={65535}
              value={directPort}
              onChange={(e) => setDirectPort(e.target.value)}
            />
          </div>
          <button
            type="button"
            className="btn"
            disabled={busy || session.phase === "connected"}
            onClick={() =>
              onBeginDirectConnection("127.0.0.1", Number(directPort) || 38271)
            }
          >
            <span>Connect Loopback</span>
          </button>
        </div>
      </section>
    </>
  );
}
