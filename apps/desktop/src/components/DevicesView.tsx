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
import {
  GlassButton,
  GlassDialog,
  GlassInput,
  GlassSurface,
  StatusIndicator,
} from "./ui";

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
  const [forgetTarget, setForgetTarget] = useState<KnownDevicePreference | null>(null);

  const usbDevices = devices.filter(
    (d) => !isWirelessSerial(d.serial) && d.state === "device",
  );

  return (
    <>
      <div className="page-action-bar">
        <StatusIndicator
          tone={devices.length > 0 ? "ok" : "idle"}
          showDot
          label={`${devices.length} phone${devices.length === 1 ? "" : "s"} found`}
        />
        <GlassButton
          variant="secondary"
          disabled={busy}
          icon={<RefreshCw size={15} />}
          onClick={onRefresh}
        >
          Scan for Phones
        </GlassButton>
      </div>

      <GlassSurface as="section" material="regular" padding="standard" radius="standard">
        <div className="card-header">
          <div>
            <h2 className="card-title">Connected &amp; Nearby Phones</h2>
            <p className="card-desc">
              Select a phone and click Connect — companion installation runs automatically when needed.
            </p>
          </div>
          <StatusIndicator mono label={`${devices.length} found`} />
        </div>

        {devices.length === 0 ? (
          <div className="empty-state">
            <Smartphone size={24} style={{ marginBottom: 8, opacity: 0.72 }} />
            <div style={{ fontWeight: 600, color: "var(--text-primary)" }}>
              No phones detected right now
            </div>
            <div style={{ marginTop: 4, fontSize: 12.5 }}>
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
                  className={`device-card ${isConnected ? "connected" : ""} ${
                    isSelected ? "selected" : ""
                  }`}
                  onClick={() => onSelectSerial(device.serial)}
                >
                  <div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <strong>{device.model ?? "Android Phone"}</strong>
                      <StatusIndicator
                        icon={isWifi ? <Wifi size={11} /> : <Usb size={11} />}
                        label={isWifi ? "Wi-Fi" : "USB"}
                      />
                      {isConnected ? (
                        <StatusIndicator tone="ok" label="Connected" />
                      ) : isAuthorized ? (
                        <StatusIndicator tone="ok" label="Ready" />
                      ) : device.state === "unauthorized" ? (
                        <StatusIndicator
                          tone="warn"
                          icon={<ShieldAlert size={11} />}
                          label="Needs Phone Approval"
                        />
                      ) : (
                        <StatusIndicator tone="err" label="Offline" />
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
                        <GlassButton
                          variant="secondary"
                          disabled={busy || !env?.bundledApkExists}
                          title="Install or update DroidBridge Mobile APK"
                          icon={<Download size={14} />}
                          onClick={() => onInstallCompanion(device.serial)}
                        >
                          {device.companionInstalled ? "Update App" : "Install App"}
                        </GlassButton>
                        {device.companionInstalled && (
                          <GlassButton
                            variant="secondary"
                            disabled={busy}
                            icon={<Play size={14} />}
                            onClick={() => onLaunchCompanion(device.serial)}
                          >
                            Open App
                          </GlassButton>
                        )}
                      </>
                    )}
                    {isConnected ? (
                      <GlassButton
                        variant="danger"
                        disabled={busy}
                        icon={<Unplug size={14} />}
                        onClick={onDisconnect}
                      >
                        Disconnect
                      </GlassButton>
                    ) : (
                      <GlassButton
                        variant="primary"
                        disabled={busy || !isAuthorized}
                        onClick={() => onBeginConnection(device.serial)}
                      >
                        Connect
                      </GlassButton>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </GlassSurface>

      <div className="grid-2">
        <GlassSurface as="section" material="regular" padding="standard" radius="standard">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                <Wifi size={16} />
                <span>Pair Phone Over Wi-Fi (Android 11+)</span>
              </h2>
              <p className="card-desc">
                Keep phone and PC on the same Wi-Fi, enable Wireless debugging on Android, then scan or pair below.
              </p>
            </div>
            <GlassButton
              variant="secondary"
              disabled={busy}
              icon={<RefreshCw size={14} />}
              onClick={onDiscoverMdns}
            >
              Scan Wi-Fi
            </GlassButton>
          </div>

          {wireless.discoveredServices.length > 0 && (
            <div className="device-list" style={{ marginBottom: 14 }}>
              {wireless.discoveredServices.map((svc) => (
                <div key={`${svc.instanceName}-${svc.address}`} className="device-card">
                  <div>
                    <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                      <strong>{svc.instanceName}</strong>
                      <StatusIndicator
                        tone={svc.isPairingService ? "warn" : "ok"}
                        label={svc.isPairingService ? "First-Time Pairing" : "Ready to Connect"}
                      />
                    </div>
                    <div className="mono" style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 4 }}>
                      {svc.address}
                    </div>
                  </div>
                  <GlassButton
                    variant="secondary"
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
                  </GlassButton>
                </div>
              ))}
            </div>
          )}

          <div className="field-stack">
            <div style={{ fontWeight: 600, fontSize: 12.5 }}>
              Step 1 · First-time pairing (Developer options → Wireless debugging → Pair with pairing code)
            </div>
            <div className="grid-3">
              <GlassInput
                mono
                placeholder="Phone Wi-Fi address"
                value={pairHost}
                onChange={(e) => setPairHost(e.target.value)}
              />
              <GlassInput
                mono
                type="number"
                placeholder="Pairing port"
                value={pairPort}
                onChange={(e) => setPairPort(e.target.value)}
              />
              <GlassInput
                mono
                type="password"
                maxLength={6}
                placeholder="6-digit code"
                value={pairCode}
                onChange={(e) => setPairCode(e.target.value.replace(/\D/g, ""))}
              />
            </div>
            <div>
              <GlassButton
                variant="secondary"
                disabled={busy || !pairHost.trim() || !pairPort || pairCode.length !== 6}
                onClick={() => {
                  onPairWireless(pairHost.trim(), Number(pairPort), pairCode);
                  setPairCode("");
                }}
              >
                Pair This Phone
              </GlassButton>
            </div>

            <div
              style={{
                fontWeight: 600,
                fontSize: 12.5,
                paddingTop: 12,
                borderTop: "1px solid var(--glass-regular-border)",
              }}
            >
              Step 2 · Connect wirelessly
            </div>
            <div className="grid-2">
              <GlassInput
                mono
                placeholder="Phone Wi-Fi address"
                value={connHost}
                onChange={(e) => setConnHost(e.target.value)}
              />
              <GlassInput
                mono
                type="number"
                placeholder="Connection port"
                value={connPort}
                onChange={(e) => setConnPort(e.target.value)}
              />
            </div>
            <div className="toolbar">
              <GlassButton
                variant="primary"
                disabled={busy || !connHost.trim() || !connPort}
                onClick={() => onConnectWireless(connHost.trim(), Number(connPort))}
              >
                Connect Over Wi-Fi
              </GlassButton>
              {wireless.activeHost && (
                <GlassButton
                  variant="secondary"
                  disabled={busy}
                  onClick={() => onReconnectWireless()}
                >
                  Reconnect
                </GlassButton>
              )}
              {wireless.phase === "connected" && (
                <GlassButton
                  variant="danger"
                  disabled={busy}
                  onClick={onDisconnectWireless}
                >
                  Disconnect Wi-Fi
                </GlassButton>
              )}
            </div>
          </div>
        </GlassSurface>

        <div className="mirror-sidebar-panel">
          <GlassSurface as="section" material="regular" padding="standard" radius="standard">
            <div className="card-header">
              <div>
                <h2 className="card-title">Previously Paired Phones</h2>
                <p className="card-desc">
                  Saved locally for quick reconnection (no codes or passwords stored).
                </p>
              </div>
            </div>
            {knownDevices.length === 0 ? (
              <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                No saved phones yet.
              </div>
            ) : (
              <div className="device-list">
                {knownDevices.map((kd) => (
                  <div key={kd.serial} className="device-card">
                    <div>
                      <div style={{ fontWeight: 600 }}>{kd.label}</div>
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                        {kd.preferredTransport === "wifi-adb" ? "Wi-Fi Phone" : "USB Phone"}
                      </div>
                    </div>
                    <div className="toolbar">
                      {kd.lastHost && kd.lastPort && (
                        <GlassButton
                          variant="secondary"
                          disabled={busy}
                          onClick={() => {
                            setConnHost(kd.lastHost ?? "");
                            setConnPort(String(kd.lastPort ?? ""));
                            onConnectWireless(kd.lastHost!, kd.lastPort!);
                          }}
                        >
                          Reconnect
                        </GlassButton>
                      )}
                      <GlassButton
                        variant="danger"
                        disabled={busy}
                        aria-label={`Forget ${kd.label}`}
                        onClick={() => setForgetTarget(kd)}
                      >
                        <Trash2 size={13} />
                      </GlassButton>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </GlassSurface>

          <GlassSurface as="section" material="regular" padding="standard" radius="standard">
            <div className="card-header">
              <div>
                <h2 className="card-title">Older Android (8–10) Wi-Fi Helper</h2>
                <p className="card-desc">
                  Optional setup if your phone is older than Android 11 (requires USB cable once).
                </p>
              </div>
              <GlassButton
                variant="secondary"
                onClick={() => setShowLegacyWifi((v) => !v)}
              >
                {showLegacyWifi ? "Hide" : "Show"}
              </GlassButton>
            </div>
            {showLegacyWifi && (
              <GlassButton
                variant="secondary"
                disabled={busy || usbDevices.length === 0}
                onClick={() => usbDevices[0] && onBootstrapLegacy(usbDevices[0].serial, 5555)}
              >
                {usbDevices[0]
                  ? `Enable Wi-Fi Mode on ${usbDevices[0].model ?? "USB Phone"}`
                  : "Plug In USB Phone First"}
              </GlassButton>
            )}
          </GlassSurface>
        </div>
      </div>

      <GlassDialog
        open={Boolean(forgetTarget)}
        title="Forget Saved Device?"
        description={`Remove "${forgetTarget?.label ?? ""}" from your local saved devices list?`}
        onClose={() => setForgetTarget(null)}
        footer={
          <>
            <GlassButton variant="secondary" onClick={() => setForgetTarget(null)}>
              Cancel
            </GlassButton>
            <GlassButton
              variant="danger"
              onClick={() => {
                if (forgetTarget) onForgetKnownDevice(forgetTarget.serial);
                setForgetTarget(null);
              }}
            >
              Forget Device
            </GlassButton>
          </>
        }
      />
    </>
  );
}
