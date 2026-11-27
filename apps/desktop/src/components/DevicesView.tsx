import { useState } from "react";
import {
  Download,
  Play,
  RefreshCw,
  ShieldAlert,
  Smartphone,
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
  onRefresh: () => void;
  onInstallCompanion: (serial: string) => void;
  onLaunchCompanion: (serial: string) => void;
  onBeginConnection: (serial: string) => void;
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
  onRefresh,
  onInstallCompanion,
  onLaunchCompanion,
  onBeginConnection,
  onDisconnect,
  onDiscoverMdns,
  onPairWireless,
  onConnectWireless,
  onBootstrapLegacy,
  onDisconnectWireless,
  onReconnectWireless,
  onForgetKnownDevice,
}: DevicesViewProps) {
  const [pairHost, setPairHost] = useState("");
  const [pairPort, setPairPort] = useState("");
  const [pairCode, setPairCode] = useState("");
  const [connHost, setConnHost] = useState(wireless.activeHost ?? "");
  const [connPort, setConnPort] = useState(
    wireless.activePort ? String(wireless.activePort) : "",
  );
  const [showLegacyWifi, setShowLegacyWifi] = useState(false);

  const usbDevices = devices.filter(
    (d) => !isWirelessSerial(d.serial) && d.state === "device",
  );

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Devices</h1>
          <p className="page-subtitle">
            Manage USB and Wi-Fi Android phones and pair new wireless devices.
          </p>
        </div>
        <div className="toolbar">
          <button type="button" className="btn" disabled={busy} onClick={onRefresh}>
            <RefreshCw size={14} />
            <span>Scan for Phones</span>
          </button>
        </div>
      </header>

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">Connected &amp; Nearby Phones</h2>
            <p className="card-desc">
              Select a phone and click Connect — companion installation runs automatically when needed.
            </p>
          </div>
          <span className="badge">{devices.length} found</span>
        </div>

        {devices.length === 0 ? (
          <div className="empty-state">
            <Smartphone size={22} style={{ marginBottom: 8, opacity: 0.7 }} />
            <div style={{ fontWeight: 600, color: "var(--text-primary)" }}>
              No phones detected right now
            </div>
            <div style={{ marginTop: 4, fontSize: 12 }}>
              Connect a phone over USB with debugging enabled, or pair wirelessly below.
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
                      <strong>{device.model ?? "Android Phone"}</strong>
                      <span className="badge">
                        {isWifi ? <Wifi size={11} /> : <Usb size={11} />}
                        {isWifi ? "Wi-Fi" : "USB"}
                      </span>
                      {isConnected ? (
                        <span className="badge ok">Connected</span>
                      ) : isAuthorized ? (
                        <span className="badge ok">Ready</span>
                      ) : device.state === "unauthorized" ? (
                        <span className="badge warn">
                          <ShieldAlert size={11} />
                          Needs Phone Approval
                        </span>
                      ) : (
                        <span className="badge err">Offline</span>
                      )}
                    </div>
                    <div style={{ marginTop: 4, fontSize: 12, color: "var(--text-secondary)" }}>
                      {device.state === "unauthorized"
                        ? "Unlock your phone and tap Allow on the debugging popup."
                        : device.companionInstalled
                          ? `DroidBridge Mobile installed (${device.companionVersion ?? "ready"})`
                          : isAuthorized
                            ? "Companion app will install automatically when connecting"
                            : "Reconnect cable or Wi-Fi network"}
                    </div>
                  </div>

                  <div className="toolbar" onClick={(e) => e.stopPropagation()}>
                    {isAuthorized && (
                      <>
                        <button
                          type="button"
                          className="btn"
                          disabled={busy || !env?.bundledApkExists}
                          title="Install or update DroidBridge Mobile APK"
                          onClick={() => onInstallCompanion(device.serial)}
                        >
                          <Download size={13} />
                          <span>{device.companionInstalled ? "Update App" : "Install App"}</span>
                        </button>
                        {device.companionInstalled && (
                          <button
                            type="button"
                            className="btn"
                            disabled={busy}
                            onClick={() => onLaunchCompanion(device.serial)}
                          >
                            <Play size={13} />
                            <span>Open App</span>
                          </button>
                        )}
                      </>
                    )}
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
                        <span>Connect</span>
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
                Pair Phone Over Wi-Fi (Android 11+)
              </h2>
              <p className="card-desc">
                Keep your phone and PC on the same Wi-Fi, turn on Wireless debugging on Android, then scan or pair below.
              </p>
            </div>
            <button
              type="button"
              className="btn"
              disabled={busy}
              onClick={onDiscoverMdns}
            >
              <RefreshCw size={13} />
              <span>Scan Wi-Fi</span>
            </button>
          </div>

          {wireless.discoveredServices.length > 0 && (
            <div className="device-list" style={{ marginBottom: 12 }}>
              {wireless.discoveredServices.map((svc) => (
                <div key={`${svc.instanceName}-${svc.address}`} className="device-card">
                  <div>
                    <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                      <strong>{svc.instanceName}</strong>
                      <span className={`badge ${svc.isPairingService ? "warn" : "ok"}`}>
                        {svc.isPairingService ? "First-Time Pairing" : "Ready to Connect"}
                      </span>
                    </div>
                    <div className="device-meta mono">{svc.address}</div>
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
                    Use
                  </button>
                </div>
              ))}
            </div>
          )}

          <div className="field-stack">
            <div style={{ fontWeight: 600, fontSize: 12 }}>
              Step 1 · First-time pairing (Developer options → Wireless debugging → Pair with pairing code)
            </div>
            <div className="grid-3">
              <input
                className="input mono"
                placeholder="Phone Wi-Fi address"
                value={pairHost}
                onChange={(e) => setPairHost(e.target.value)}
              />
              <input
                className="input mono"
                type="number"
                placeholder="Pairing port"
                value={pairPort}
                onChange={(e) => setPairPort(e.target.value)}
              />
              <input
                className="input mono"
                type="password"
                maxLength={6}
                placeholder="6-digit code"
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
                Pair This Phone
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
              Step 2 · Connect wirelessly
            </div>
            <div className="grid-2">
              <input
                className="input mono"
                placeholder="Phone Wi-Fi address"
                value={connHost}
                onChange={(e) => setConnHost(e.target.value)}
              />
              <input
                className="input mono"
                type="number"
                placeholder="Connection port"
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
                Connect Over Wi-Fi
              </button>
              {wireless.activeHost && (
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => onReconnectWireless()}
                >
                  Reconnect
                </button>
              )}
              {wireless.phase === "connected" && (
                <button
                  type="button"
                  className="btn btn-danger"
                  disabled={busy}
                  onClick={onDisconnectWireless}
                >
                  Disconnect Wi-Fi
                </button>
              )}
            </div>
          </div>
        </section>

        <div className="mirror-sidebar-panel">
          <section className="card">
            <div className="card-header">
              <div>
                <h2 className="card-title">Previously Paired Phones</h2>
                <p className="card-desc">
                  Saved locally for quick reconnection (no codes or passwords stored).
                </p>
              </div>
            </div>
            {knownDevices.length === 0 ? (
              <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                No saved phones yet.
              </div>
            ) : (
              <div className="device-list">
                {knownDevices.map((kd) => (
                  <div key={kd.serial} className="device-card">
                    <div>
                      <div style={{ fontWeight: 600 }}>{kd.label}</div>
                      <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                        {kd.preferredTransport === "wifi-adb" ? "Wi-Fi Phone" : "USB Phone"}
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
                          Reconnect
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
                <h2 className="card-title">Older Android (8–10) Wi-Fi Helper</h2>
                <p className="card-desc">
                  Optional setup if your phone is older than Android 11 (requires USB cable once).
                </p>
              </div>
              <button
                type="button"
                className="btn"
                onClick={() => setShowLegacyWifi((v) => !v)}
              >
                {showLegacyWifi ? "Hide" : "Show"}
              </button>
            </div>
            {showLegacyWifi && (
              <button
                type="button"
                className="btn"
                disabled={busy || usbDevices.length === 0}
                onClick={() => usbDevices[0] && onBootstrapLegacy(usbDevices[0].serial, 5555)}
              >
                {usbDevices[0]
                  ? `Enable Wi-Fi Mode on ${usbDevices[0].model ?? "USB Phone"}`
                  : "Plug In USB Phone First"}
              </button>
            )}
          </section>
        </div>
      </div>
    </>
  );
}
