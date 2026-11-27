import { useState } from "react";
import { Check, Copy, RefreshCw, TerminalSquare } from "lucide-react";
import type {
  AdbDevice,
  AdbEnvironmentStatus,
  ConnectionSessionInfo,
  ControlSessionStatus,
  MirrorEnvironmentStatus,
  MirrorSessionInfo,
  WirelessStateInfo,
} from "@droidbridge/shared-types";
import type { RenderTelemetry } from "./EmbeddedPhoneScreen";

interface DiagnosticsViewProps {
  env: AdbEnvironmentStatus | null;
  mirrorEnv: MirrorEnvironmentStatus | null;
  devices: AdbDevice[];
  session: ConnectionSessionInfo;
  mirror: MirrorSessionInfo;
  controlStatus: ControlSessionStatus;
  wireless: WirelessStateInfo;
  renderTelemetry: RenderTelemetry;
  busy: boolean;
  onRefresh: () => void;
  onBeginDirectConnection: (host: string, port: number) => void;
}

export function DiagnosticsView({
  env,
  mirrorEnv,
  devices,
  session,
  mirror,
  controlStatus,
  wireless,
  renderTelemetry,
  busy,
  onRefresh,
  onBeginDirectConnection,
}: DiagnosticsViewProps) {
  const [copied, setCopied] = useState(false);
  const [loopbackPort, setLoopbackPort] = useState("38271");

  const snapshot = {
    generatedAt: new Date().toISOString(),
    adb: {
      available: env?.available ?? false,
      version: env?.version ?? null,
      executablePath: env?.executablePath ?? null,
      bundledApkExists: env?.bundledApkExists ?? false,
    },
    devices: devices.map((d) => ({
      model: d.model,
      serial: d.serial,
      state: d.state,
      companionInstalled: d.companionInstalled,
      companionVersion: d.companionVersion,
    })),
    companionSession: {
      phase: session.phase,
      transport: session.transport,
      deviceSerial: session.deviceSerial,
      localPort: session.localPort,
      remotePort: session.remotePort,
      lastPingRttMs: session.lastPingRttMs,
      lastError: session.lastError,
    },
    wireless: {
      phase: wireless.phase,
      selectedTransport: wireless.selectedTransport,
      mdnsSupported: wireless.mdnsSupported,
      activeSerial: wireless.activeSerial,
      lastError: wireless.lastError,
    },
    videoEngine: {
      available: mirrorEnv?.available ?? false,
      scrcpyVersion: mirrorEnv?.scrcpyVersion ?? null,
      phase: mirror.phase,
      decoder: mirror.decoderName,
      packetsReceived: mirror.packetsReceived,
      framesDecoded: mirror.framesDecoded,
      nonBlackFrames: mirror.nonBlackFrames,
      dimensions:
        mirror.streamWidth && mirror.streamHeight
          ? `${mirror.streamWidth}x${mirror.streamHeight}`
          : null,
      orientation: mirror.orientation,
      wsPort: mirror.wsPort,
      diagnosticReason: mirror.diagnosticReason,
      pipelineMetrics: mirror.pipelineMetrics ?? null,
      lastError: mirror.lastError,
    },
    renderer: {
      backend: "WebGL2 YUV420p Canvas",
      wsConnected: renderTelemetry.wsConnected,
      renderedFrames: renderTelemetry.renderedFrames,
      fps: renderTelemetry.fps,
      wsFramesReceived: renderTelemetry.wsFramesReceived ?? 0,
      uniqueSeqRendered: renderTelemetry.uniqueSeqRendered ?? 0,
      staleFrames: renderTelemetry.staleFrames ?? 0,
      avgUploadMs: renderTelemetry.avgUploadMs ?? 0,
      avgDrawMs: renderTelemetry.avgDrawMs ?? 0,
      avgFrameGapMs: renderTelemetry.avgFrameGapMs ?? 0,
      maxFrameGapMs: renderTelemetry.maxFrameGapMs ?? 0,
      renderError: renderTelemetry.renderError,
    },
    inputChannel: {
      active: controlStatus.active,
      mode: controlStatus.mode,
      profileName: controlStatus.profileName,
      activePointers: controlStatus.activePointers,
      displaySize:
        controlStatus.displayWidth && controlStatus.displayHeight
          ? `${controlStatus.displayWidth}x${controlStatus.displayHeight}`
          : null,
      lastError: controlStatus.lastError,
    },
    recentLogs: mirror.recentLogs.slice(-15),
  };

  const handleCopy = () => {
    void navigator.clipboard
      .writeText(JSON.stringify(snapshot, null, 2))
      .then(() => {
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
      });
  };

  return (
    <>
      <header className="page-header">
        <div>
          <h1 className="page-title">Advanced Diagnostics</h1>
          <p className="page-subtitle">
            Technical ADB, companion, video packet, FFmpeg decoder, renderer, and input
            telemetry (credentials are never logged).
          </p>
        </div>
        <div className="toolbar">
          <button type="button" className="btn" disabled={busy} onClick={onRefresh}>
            <RefreshCw size={14} />
            <span>Refresh</span>
          </button>
          <button type="button" className="btn btn-primary" onClick={handleCopy}>
            {copied ? <Check size={14} /> : <Copy size={14} />}
            <span>{copied ? "Copied Snapshot" : "Copy Diagnostics"}</span>
          </button>
        </div>
      </header>

      <div className="grid-2">
        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">ADB &amp; Companion Link</h2>
              <p className="card-desc">Authoritative toolchain and authentication state</p>
            </div>
            <span className={`badge ${env?.available ? "ok" : "err"}`}>
              {env?.available ? "ADB Ready" : "ADB Missing"}
            </span>
          </div>
          <div className="kv-grid">
            <div className="kv-item">
              <div className="kv-label">ADB Status</div>
              <div className="kv-value mono">{env?.version ?? "Unavailable"}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Detected Devices</div>
              <div className="kv-value mono">
                {devices.length === 0
                  ? "None"
                  : devices.map((d) => `${d.serial} (${d.state})`).join(", ")}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Companion Status</div>
              <div className="kv-value mono">
                {session.phase} ({session.transport})
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Wireless Engine</div>
              <div className="kv-value mono">
                {wireless.phase} · mDNS={wireless.mdnsSupported ? "yes" : "no"}
              </div>
            </div>
          </div>
        </section>

        <section className="card">
          <div className="card-header">
            <div>
              <h2 className="card-title">Video Stream, Decoder &amp; Input</h2>
              <p className="card-desc">Embedded scrcpy v5.0.1 &amp; WebGL2 pipeline health</p>
            </div>
            <span
              className={`badge ${
                mirror.phase === "streaming"
                  ? "ok"
                  : mirror.phase === "error"
                    ? "err"
                    : ""
              }`}
            >
              {mirror.phase}
            </span>
          </div>
          <div className="kv-grid">
            <div className="kv-item">
              <div className="kv-label">scrcpy Engine</div>
              <div className="kv-value mono">
                {mirrorEnv?.scrcpyVersion ?? "Unavailable"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Video Packets / Frames</div>
              <div className="kv-value mono">
                {mirror.packetsReceived} pkts · {mirror.framesDecoded} dec ({mirror.nonBlackFrames} visible)
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Decoder &amp; Surface</div>
              <div className="kv-value mono">
                {mirror.decoderName ?? "avcodec-63"} ·{" "}
                {renderTelemetry.wsConnected
                  ? `WebGL2 ${renderTelemetry.renderedFrames}f (${renderTelemetry.fps} FPS)`
                  : "WebGL2 idle"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Input Channel</div>
              <div className="kv-value mono">
                {controlStatus.active ? `${controlStatus.mode} (${controlStatus.activePointers} ptrs)` : "Inactive"}
              </div>
            </div>
          </div>
        </section>
      </div>

      {(session.lastError || mirror.lastError || controlStatus.lastError || renderTelemetry.renderError) && (
        <section className="alert err">
          <div>
            <div className="alert-title">Last Technical Error Details</div>
            <div className="mono" style={{ fontSize: 12, color: "var(--text-secondary)" }}>
              {mirror.lastError ??
                renderTelemetry.renderError ??
                controlStatus.lastError ??
                session.lastError}
            </div>
          </div>
        </section>
      )}

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">Recent Stream &amp; Engine Logs</h2>
            <p className="card-desc">Sanitized backend diagnostics</p>
          </div>
        </div>
        <div className="engine-log-box mono">
          {mirror.recentLogs.length === 0
            ? "No engine logs recorded in this session."
            : mirror.recentLogs.join("\n")}
        </div>
      </section>

      <section className="card">
        <div className="card-header">
          <div>
            <h2 className="card-title">
              <TerminalSquare size={15} style={{ verticalAlign: "-2px", marginRight: 6 }} />
              Developer Loopback Companion Test
            </h2>
            <p className="card-desc">
              Connect to a local mock companion TCP process on 127.0.0.1 for protocol verification.
            </p>
          </div>
        </div>
        <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
          <input
            className="input mono"
            style={{ width: 140 }}
            type="number"
            min={1024}
            max={65535}
            value={loopbackPort}
            onChange={(e) => setLoopbackPort(e.target.value)}
          />
          <button
            type="button"
            className="btn"
            disabled={busy || session.phase === "connected"}
            onClick={() => onBeginDirectConnection("127.0.0.1", Number(loopbackPort) || 38271)}
          >
            Connect Mock Loopback
          </button>
        </div>
      </section>
    </>
  );
}
