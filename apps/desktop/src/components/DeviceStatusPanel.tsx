import { Activity, BatteryCharging, RefreshCw, Unplug } from "lucide-react";
import type { ConnectionSessionInfo } from "@droidbridge/shared-types";

interface DeviceStatusPanelProps {
  session: ConnectionSessionInfo;
  busy: boolean;
  onRefreshStatus: () => void;
  onPing: () => void;
  onDisconnect: () => void;
}

export function DeviceStatusPanel({
  session,
  busy,
  onRefreshStatus,
  onPing,
  onDisconnect,
}: DeviceStatusPanelProps) {
  const status = session.deviceStatus;
  if (!status) {
    return null;
  }
  const isMockLoopback = session.deviceSerial?.startsWith("loopback:") ?? false;

  return (
    <section className="card">
      <div className="card-header">
        <div>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <h2 className="card-title">{status.deviceName}</h2>
            {isMockLoopback && <span className="badge warn">TEST MODE (LOOPBACK)</span>}
          </div>
          <p className="card-desc">
            {status.manufacturer} {status.model} · Android {status.androidVersion} (API{" "}
            {status.sdkInt})
          </p>
        </div>
        <div className="toolbar">
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={onPing}
          >
            <Activity size={14} />
            <span>Ping</span>
          </button>
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={onRefreshStatus}
          >
            <RefreshCw size={14} />
            <span>Refresh</span>
          </button>
          <button
            type="button"
            className="btn btn-danger"
            disabled={busy}
            onClick={onDisconnect}
          >
            <Unplug size={14} />
            <span>Disconnect</span>
          </button>
        </div>
      </div>

      <div className="kv-grid">
        <div className="kv-item">
          <div className="kv-label">Battery</div>
          <div className="kv-value">
            <BatteryCharging
              size={13}
              style={{ verticalAlign: "-2px", marginRight: 5 }}
            />
            {status.battery.levelPercent}% (
            {status.battery.isCharging
              ? `Charging · ${status.battery.chargeSource}`
              : "Discharging"}
            )
          </div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Orientation</div>
          <div className="kv-value">{status.orientation}</div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Companion Version</div>
          <div className="kv-value mono">{status.companionVersion}</div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Latency (PING/PONG)</div>
          <div className="kv-value mono">
            {session.lastPingRttMs !== null ? `${session.lastPingRttMs} ms` : "—"}
          </div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Transport</div>
          <div className="kv-value mono">
            {isMockLoopback
              ? `Mock Loopback (127.0.0.1:${session.localPort ?? "—"})`
              : session.transport === "wifi-adb"
                ? `Wi-Fi ADB (127.0.0.1:${session.localPort ?? "—"})`
                : session.transport === "usb-adb"
                  ? `USB ADB (127.0.0.1:${session.localPort ?? "—"})`
                  : `Loopback (127.0.0.1:${session.localPort ?? "—"})`}
          </div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Session ID</div>
          <div className="kv-value mono">{session.sessionId ?? "—"}</div>
        </div>
      </div>
    </section>
  );
}
