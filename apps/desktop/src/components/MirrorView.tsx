import {
  AlertTriangle,
  ExternalLink,
  Maximize2,
  Minimize2,
  MonitorPlay,
  Play,
  RefreshCw,
  Square,
} from "lucide-react";
import type {
  AdbDevice,
  ConnectionSessionInfo,
  MirrorConfig,
  MirrorEnvironmentStatus,
  MirrorSessionInfo,
} from "@droidbridge/shared-types";

interface MirrorViewProps {
  devices: AdbDevice[];
  selectedSerial: string | null;
  session: ConnectionSessionInfo;
  mirrorEnv: MirrorEnvironmentStatus | null;
  mirror: MirrorSessionInfo;
  config: MirrorConfig;
  busy: boolean;
  errorMessage: string | null;
  onSelectSerial: (serial: string) => void;
  onChangeConfig: (next: MirrorConfig) => void;
  onRefresh: () => void;
  onStartMirroring: (serial: string) => void;
  onStopMirroring: () => void;
  onToggleFullscreen: () => void;
  onFocusMirrorWindow: () => void;
}

export function MirrorView({
  devices,
  selectedSerial,
  session,
  mirrorEnv,
  mirror,
  config,
  busy,
  errorMessage,
  onSelectSerial,
  onChangeConfig,
  onRefresh,
  onStartMirroring,
  onStopMirroring,
  onToggleFullscreen,
  onFocusMirrorWindow,
}: MirrorViewProps) {
  const authorizedDevices = devices.filter((d) => d.state === "device");
  const activeDevice =
    devices.find((d) => d.serial === (mirror.deviceSerial ?? selectedSerial)) ??
    authorizedDevices[0] ??
    devices[0] ??
    null;

  const isStreaming =
    mirror.phase === "streaming" || mirror.phase === "starting";
  const canStart =
    !busy &&
    !isStreaming &&
    Boolean(mirrorEnv?.available) &&
    activeDevice !== null &&
    activeDevice.state === "device";

  const activeOrientation =
    mirror.orientation !== "unknown"
      ? mirror.orientation
      : session.deviceStatus?.orientation ?? "unknown";

  const displayError = errorMessage ?? mirror.lastError;

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Play / Mirror</h1>
          <p className="page-subtitle">
            Real-time Android screen mirroring powered by bundled scrcpy{" "}
            {mirrorEnv?.scrcpyVersion ? `(${mirrorEnv.scrcpyVersion})` : ""}.
          </p>
        </div>
        <div className="toolbar">
          <button type="button" className="btn" disabled={busy} onClick={onRefresh}>
            <RefreshCw size={14} />
            <span>Refresh</span>
          </button>
          {isStreaming ? (
            <>
              <button
                type="button"
                className="btn"
                disabled={busy || !mirror.windowFound}
                onClick={onFocusMirrorWindow}
              >
                <ExternalLink size={14} />
                <span>Focus Viewer</span>
              </button>
              <button
                type="button"
                className="btn"
                disabled={busy || !mirror.windowFound}
                onClick={onToggleFullscreen}
              >
                {mirror.fullscreen ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
                <span>{mirror.fullscreen ? "Exit Fullscreen" : "Fullscreen"}</span>
              </button>
              <button
                type="button"
                className="btn btn-danger"
                disabled={busy}
                onClick={onStopMirroring}
              >
                <Square size={14} />
                <span>Stop Mirroring</span>
              </button>
            </>
          ) : (
            <button
              type="button"
              className="btn btn-primary"
              disabled={!canStart}
              onClick={() => activeDevice && onStartMirroring(activeDevice.serial)}
            >
              <Play size={14} />
              <span>Start Mirroring</span>
            </button>
          )}
        </div>
      </header>

      {mirrorEnv && !mirrorEnv.available && (
        <div className="alert err">
          <div>
            <div className="alert-title">
              <AlertTriangle
                size={14}
                style={{ verticalAlign: "-2px", marginRight: 6 }}
              />
              Mirroring engine unavailable
            </div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              {mirrorEnv.error ?? "Bundled scrcpy runtime could not be verified."}
            </div>
          </div>
        </div>
      )}

      {displayError && (
        <div className="alert err">
          <div>
            <div className="alert-title">Mirroring Notice</div>
            <div style={{ color: "var(--text-secondary)", fontSize: 12 }}>
              {displayError}
            </div>
          </div>
        </div>
      )}

      <div className="mirror-layout">
        <section className="card mirror-stage">
          <div className="card-header">
            <div>
              <h2 className="card-title">
                <MonitorPlay
                  size={15}
                  style={{ verticalAlign: "-2px", marginRight: 6 }}
                />
                Android Screen Viewport
              </h2>
              <p className="card-desc">
                Managed native SDL3/FFmpeg viewer window (zero frame-copy overhead for
                4 GB RAM Windows systems).
              </p>
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <span
                className={`badge ${
                  mirror.phase === "streaming"
                    ? "ok"
                    : mirror.phase === "starting"
                      ? "warn"
                      : mirror.phase === "error"
                        ? "err"
                        : ""
                }`}
              >
                {mirror.phase === "streaming"
                  ? "Streaming Live"
                  : mirror.phase === "starting"
                    ? "Starting Engine"
                    : mirror.phase === "error"
                      ? "Stopped (Error)"
                      : "Viewer Idle"}
              </span>
              <span className="badge mono">
                Orientation: {activeOrientation}
              </span>
            </div>
          </div>

          <div className="mirror-viewport-box">
            {isStreaming ? (
              <div className="mirror-live-summary">
                <div className="mirror-live-title">
                  {mirror.windowFound
                    ? "Live Screen Stream Active in Managed Viewer Window"
                    : "Negotiating Video Stream with Android Device..."}
                </div>
                <p className="mirror-live-sub">
                  Device <span className="mono">{mirror.deviceSerial}</span> is
                  streaming directly in the native{" "}
                  <span className="mono">
                    DroidBridge Mirror — {mirror.deviceSerial}
                  </span>{" "}
                  window. Rotate your phone to switch dynamically between portrait and
                  landscape.
                </p>
                <div className="kv-grid" style={{ width: "100%", maxWidth: 620 }}>
                  <div className="kv-item">
                    <div className="kv-label">Live Stream Texture</div>
                    <div className="kv-value mono">
                      {mirror.streamWidth && mirror.streamHeight
                        ? `${mirror.streamWidth} × ${mirror.streamHeight}`
                        : "Waiting for frame"}
                    </div>
                  </div>
                  <div className="kv-item">
                    <div className="kv-label">Orientation</div>
                    <div className="kv-value">{activeOrientation}</div>
                  </div>
                  <div className="kv-item">
                    <div className="kv-label">Profile</div>
                    <div className="kv-value mono">
                      {mirror.config.maxSize === 0
                        ? "Native"
                        : `${mirror.config.maxSize}px`}{" "}
                      · {mirror.config.maxFps} FPS · {mirror.config.videoBitRate}
                    </div>
                  </div>
                  <div className="kv-item">
                    <div className="kv-label">Process PID</div>
                    <div className="kv-value mono">{mirror.pid ?? "—"}</div>
                  </div>
                </div>
              </div>
            ) : activeDevice === null ? (
              <div className="mirror-live-summary">
                <div className="mirror-live-title">No Android Device Connected</div>
                <p className="mirror-live-sub">
                  Connect an Android device via USB with USB Debugging enabled, then
                  click <strong>Refresh</strong>.
                </p>
              </div>
            ) : activeDevice.state !== "device" ? (
              <div className="mirror-live-summary">
                <div className="mirror-live-title">
                  Device {activeDevice.serial} is {activeDevice.state}
                </div>
                <p className="mirror-live-sub">
                  {activeDevice.state === "unauthorized"
                    ? "Unlock your phone and accept the \"Allow USB debugging?\" prompt before mirroring."
                    : "Reconnect the USB cable and verify USB Debugging is enabled."}
                </p>
              </div>
            ) : (
              <div className="mirror-live-summary">
                <div className="mirror-live-title">
                  Ready to Mirror {activeDevice.model ?? activeDevice.serial}
                </div>
                <p className="mirror-live-sub">
                  Default conservative profile (1280px max, 30 FPS, 4 Mbps) is selected
                  for smooth performance on 4 GB RAM PCs. Click{" "}
                  <strong>Start Mirroring</strong> to launch the managed viewer.
                </p>
              </div>
            )}
          </div>
        </section>

        <aside className="mirror-sidebar-panel">
          <section className="card">
            <div className="card-header">
              <div>
                <h2 className="card-title">Stream Profile</h2>
                <p className="card-desc">Applied when starting mirroring</p>
              </div>
            </div>

            <div className="field-stack">
              <div className="field-group">
                <label className="field-label" htmlFor="mirror-device-select">
                  Target USB Device
                </label>
                <select
                  id="mirror-device-select"
                  className="input"
                  disabled={isStreaming || devices.length === 0}
                  value={activeDevice?.serial ?? ""}
                  onChange={(e) => onSelectSerial(e.target.value)}
                >
                  {devices.length === 0 ? (
                    <option value="">No USB devices</option>
                  ) : (
                    devices.map((d) => (
                      <option key={d.serial} value={d.serial}>
                        {(d.model ?? d.serial) + ` (${d.state})`}
                      </option>
                    ))
                  )}
                </select>
              </div>

              <div className="field-group">
                <label className="field-label" htmlFor="mirror-res-select">
                  Max Resolution (Long Edge)
                </label>
                <select
                  id="mirror-res-select"
                  className="input"
                  disabled={isStreaming}
                  value={config.maxSize}
                  onChange={(e) =>
                    onChangeConfig({ ...config, maxSize: Number(e.target.value) })
                  }
                >
                  <option value={720}>720p (Low RAM / Battery Saver)</option>
                  <option value={1080}>1080px</option>
                  <option value={1280}>1280px (Default · 4 GB RAM Safe)</option>
                  <option value={1600}>1600px</option>
                  <option value={1920}>1920px (High Quality)</option>
                  <option value={0}>Native Device Resolution</option>
                </select>
              </div>

              <div className="field-group">
                <label className="field-label" htmlFor="mirror-fps-select">
                  Target Frame Rate (FPS)
                </label>
                <select
                  id="mirror-fps-select"
                  className="input"
                  disabled={isStreaming}
                  value={config.maxFps}
                  onChange={(e) =>
                    onChangeConfig({ ...config, maxFps: Number(e.target.value) })
                  }
                >
                  <option value={24}>24 FPS</option>
                  <option value={30}>30 FPS (Default · Conservative)</option>
                  <option value={45}>45 FPS</option>
                  <option value={60}>60 FPS (Higher CPU/GPU)</option>
                </select>
              </div>

              <div className="field-group">
                <label className="field-label" htmlFor="mirror-bitrate-select">
                  Video Bitrate
                </label>
                <select
                  id="mirror-bitrate-select"
                  className="input"
                  disabled={isStreaming}
                  value={config.videoBitRate}
                  onChange={(e) =>
                    onChangeConfig({ ...config, videoBitRate: e.target.value })
                  }
                >
                  <option value="2M">2 Mbps (Low Bandwidth)</option>
                  <option value="4M">4 Mbps (Default · Balanced)</option>
                  <option value="8M">8 Mbps (Sharp)</option>
                  <option value="12M">12 Mbps (High)</option>
                </select>
              </div>

              <label className="checkbox-row" style={{ marginTop: 4 }}>
                <input
                  type="checkbox"
                  disabled={isStreaming}
                  checked={config.fullscreen}
                  onChange={(e) =>
                    onChangeConfig({ ...config, fullscreen: e.target.checked })
                  }
                />
                <span>Launch directly in fullscreen</span>
              </label>
            </div>
          </section>

          <section className="card">
            <div className="card-header">
              <div>
                <h2 className="card-title">Companion &amp; Engine Log</h2>
                <p className="card-desc">
                  Companion port 38271 runs independently of scrcpy
                </p>
              </div>
              <span className="badge">
                {session.phase === "connected" ? "Companion Paired" : "Standalone USB"}
              </span>
            </div>
            <div className="engine-log-box mono">
              {mirror.recentLogs.length === 0
                ? "No mirroring events yet."
                : mirror.recentLogs.slice(-8).join("\n")}
            </div>
          </section>
        </aside>
      </div>
    </>
  );
}
