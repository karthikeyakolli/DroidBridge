import { Activity, BatteryCharging, RefreshCw, Unplug } from "lucide-react";
import type { ConnectionSessionInfo } from "@droidbridge/shared-types";
import { GlassButton, GlassSurface, StatusIndicator } from "./ui";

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
  const transportLabel = isMockLoopback
    ? "Local Test Channel"
    : session.transport === "wifi-adb" || session.transport === "wifi-tcp"
      ? "Wi-Fi Connection"
      : "USB Cable";

  return (
    <GlassSurface as="section" material="regular" padding="standard" radius="standard">
      <div className="card-header">
        <div>
          <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <h2 className="card-title">{status.deviceName}</h2>
            <StatusIndicator tone="ok" showDot label="Active Link" />
            {isMockLoopback && <StatusIndicator tone="warn" label="Test Mode" />}
          </div>
          <p className="card-desc">
            {status.manufacturer} {status.model} · Android {status.androidVersion} (API{" "}
            {status.sdkInt})
          </p>
        </div>
        <div className="toolbar">
          <GlassButton
            variant="secondary"
            disabled={busy}
            icon={<Activity size={15} />}
            onClick={onPing}
          >
            Ping
          </GlassButton>
          <GlassButton
            variant="secondary"
            disabled={busy}
            icon={<RefreshCw size={15} />}
            onClick={onRefreshStatus}
          >
            Refresh
          </GlassButton>
          <GlassButton
            variant="danger"
            disabled={busy}
            icon={<Unplug size={15} />}
            onClick={onDisconnect}
          >
            Disconnect
          </GlassButton>
        </div>
      </div>

      <div className="kv-grid">
        <div className="kv-item">
          <div className="kv-label">Battery</div>
          <div className="kv-value tabular">
            <BatteryCharging
              size={14}
              style={{ verticalAlign: "-2px", marginRight: 6, color: "var(--status-ok)" }}
            />
            {status.battery.levelPercent}% ·{" "}
            {status.battery.isCharging
              ? `Charging (${status.battery.chargeSource})`
              : "On Battery"}
          </div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Display Orientation</div>
          <div className="kv-value" style={{ textTransform: "capitalize" }}>
            {status.orientation.replace("_", " ")}
          </div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Companion Version</div>
          <div className="kv-value mono tabular">{status.companionVersion}</div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Link Response</div>
          <div className="kv-value mono tabular">
            {session.lastPingRttMs !== null ? `${session.lastPingRttMs} ms` : "—"}
          </div>
        </div>
        <div className="kv-item">
          <div className="kv-label">Connection Method</div>
          <div className="kv-value">{transportLabel}</div>
        </div>
      </div>
    </GlassSurface>
  );
}
