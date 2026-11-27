import { useState, type ReactNode } from "react";
import {
  Check,
  ChevronDown,
  ChevronRight,
  Copy,
  RefreshCw,
  TerminalSquare,
} from "lucide-react";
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
import { GlassButton, GlassInput, StatusIndicator } from "./ui";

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

function CollapsibleSection({
  title,
  badge,
  defaultOpen = true,
  children,
}: {
  title: string;
  badge?: ReactNode;
  defaultOpen?: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <section className="diag-accordion">
      <button
        type="button"
        className="diag-accordion-trigger"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <span style={{ display: "flex", alignItems: "center", gap: 8 }}>
          {open ? <ChevronDown size={16} /> : <ChevronRight size={16} />}
          <span>{title}</span>
        </span>
        {badge}
      </button>
      {open && <div className="diag-accordion-body">{children}</div>}
    </section>
  );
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

  const pm = mirror.pipelineMetrics;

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
      <div className="page-action-bar">
        <span style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>
          Sanitized telemetry snapshot for ADB, Companion, FFmpeg Decoder, WebSocket, WebGL2 &amp; Input.
        </span>
        <div className="toolbar">
          <GlassButton
            variant="secondary"
            disabled={busy}
            icon={<RefreshCw size={14} />}
            onClick={onRefresh}
          >
            Refresh
          </GlassButton>
          <GlassButton
            variant="primary"
            icon={copied ? <Check size={15} /> : <Copy size={15} />}
            onClick={handleCopy}
          >
            {copied ? "Copied Snapshot" : "Copy Diagnostics"}
          </GlassButton>
        </div>
      </div>

      {(session.lastError || mirror.lastError || controlStatus.lastError || renderTelemetry.renderError) && (
        <section className="alert err">
          <div>
            <div className="alert-title">Last Technical Error Details</div>
            <div className="mono" style={{ fontSize: 12, color: "var(--text-secondary)", marginTop: 4 }}>
              {mirror.lastError ??
                renderTelemetry.renderError ??
                controlStatus.lastError ??
                session.lastError}
            </div>
          </div>
        </section>
      )}

      <div className="field-stack" style={{ gap: 12 }}>
        <CollapsibleSection
          title="ADB & Toolchain"
          badge={
            <StatusIndicator
              tone={env?.available ? "ok" : "err"}
              label={env?.available ? "ADB Ready" : "ADB Missing"}
            />
          }
        >
          <div className="kv-grid" style={{ paddingTop: 12 }}>
            <div className="kv-item">
              <div className="kv-label">ADB Version</div>
              <div className="kv-value mono">{env?.version ?? "Unavailable"}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Executable Path</div>
              <div className="kv-value mono" style={{ wordBreak: "break-all" }}>
                {env?.executablePath ?? "—"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Bundled Companion APK</div>
              <div className="kv-value mono">
                {env?.bundledApkExists ? "Present" : "Missing"}
              </div>
            </div>
          </div>
        </CollapsibleSection>

        <CollapsibleSection
          title="Device Connection & Network"
          badge={<StatusIndicator mono label={`${devices.length} device(s)`} />}
        >
          <div className="kv-grid" style={{ paddingTop: 12 }}>
            <div className="kv-item">
              <div className="kv-label">Detected Serials</div>
              <div className="kv-value mono">
                {devices.length === 0
                  ? "None"
                  : devices.map((d) => `${d.serial} (${d.state})`).join(", ")}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Wireless Phase</div>
              <div className="kv-value mono">
                {wireless.phase} · mDNS={wireless.mdnsSupported ? "yes" : "no"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Active Wireless Endpoint</div>
              <div className="kv-value mono">
                {wireless.activeHost && wireless.activePort
                  ? `${wireless.activeHost}:${wireless.activePort}`
                  : "—"}
              </div>
            </div>
          </div>
        </CollapsibleSection>

        <CollapsibleSection
          title="Companion Session"
          badge={<StatusIndicator tone={session.phase === "connected" ? "ok" : "idle"} label={session.phase} />}
        >
          <div className="kv-grid" style={{ paddingTop: 12 }}>
            <div className="kv-item">
              <div className="kv-label">Session Transport</div>
              <div className="kv-value mono">{session.transport}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Forwarded Loopback Port</div>
              <div className="kv-value mono tabular">
                {session.localPort ?? "—"} → {session.remotePort}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Ping RTT</div>
              <div className="kv-value mono tabular">
                {session.lastPingRttMs !== null ? `${session.lastPingRttMs} ms` : "—"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Session ID</div>
              <div className="kv-value mono">{session.sessionId ?? "—"}</div>
            </div>
          </div>
        </CollapsibleSection>

        <CollapsibleSection
          title="Decoder & Process Status"
          badge={
            <StatusIndicator
              tone={mirror.phase === "streaming" ? "ok" : mirror.phase === "error" ? "err" : "idle"}
              label={mirror.phase}
            />
          }
        >
          <div className="kv-grid" style={{ paddingTop: 12 }}>
            <div className="kv-item">
              <div className="kv-label">scrcpy Engine</div>
              <div className="kv-value mono">{mirrorEnv?.scrcpyVersion ?? "Unavailable"}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Decoder</div>
              <div className="kv-value mono">{mirror.decoderName ?? "avcodec-63 (H.264)"}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Packets / Decoded</div>
              <div className="kv-value mono tabular">
                {mirror.packetsReceived} pkts · {mirror.framesDecoded} dec ({mirror.nonBlackFrames} visible)
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Avg / Max Decode Latency</div>
              <div className="kv-value mono tabular">
                {pm ? `${(pm.avgDecodeUs / 1000).toFixed(2)} ms / ${(pm.maxDecodeUs / 1000).toFixed(2)} ms` : "—"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Target vs Stream Bitrate</div>
              <div className="kv-value mono tabular">
                {mirror.config.maxFps} FPS@{mirror.config.videoBitRate} · {pm ? `${pm.bitrateKbps} kbps` : "—"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">PID / Resizes / Errors</div>
              <div className="kv-value mono tabular">
                pid={mirror.pid ?? "—"} · resets={pm?.resolutionChanges ?? 0} · err={pm?.decoderErrors ?? 0}
              </div>
            </div>
          </div>
        </CollapsibleSection>

        <CollapsibleSection
          title="WebSocket & WebGL2 Renderer"
          badge={
            <StatusIndicator
              tone={renderTelemetry.wsConnected ? "ok" : "idle"}
              label={renderTelemetry.wsConnected ? `${renderTelemetry.fps} FPS` : "Idle"}
            />
          }
        >
          <div className="kv-grid" style={{ paddingTop: 12 }}>
            <div className="kv-item">
              <div className="kv-label">WS Loopback Port</div>
              <div className="kv-value mono tabular">{mirror.wsPort ?? "—"}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">WS Frames Sent / Coalesced</div>
              <div className="kv-value mono tabular">
                {pm ? `${pm.wsFramesSent} / ${pm.wsCoalescedFrames} (err=${pm.wsErrors})` : "—"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Avg WS Vectored Send</div>
              <div className="kv-value mono tabular">
                {pm ? `${(pm.avgWsSendUs / 1000).toFixed(2)} ms` : "—"}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">WebGL2 Rendered / Stale</div>
              <div className="kv-value mono tabular">
                {renderTelemetry.renderedFrames} ({renderTelemetry.fps} FPS) · stale={renderTelemetry.staleFrames ?? 0}
              </div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Texture Upload / Draw</div>
              <div className="kv-value mono tabular">
                {renderTelemetry.avgUploadMs ?? 0} ms / {renderTelemetry.avgDrawMs ?? 0} ms
              </div>
            </div>
          </div>
        </CollapsibleSection>

        <CollapsibleSection
          title="Input Channel"
          badge={<StatusIndicator tone={controlStatus.active ? "ok" : "idle"} label={controlStatus.active ? controlStatus.mode : "Inactive"} />}
          defaultOpen={false}
        >
          <div className="kv-grid" style={{ paddingTop: 12 }}>
            <div className="kv-item">
              <div className="kv-label">Profile</div>
              <div className="kv-value">{controlStatus.profileName ?? "—"}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Active Pointers</div>
              <div className="kv-value mono tabular">{controlStatus.activePointers}</div>
            </div>
            <div className="kv-item">
              <div className="kv-label">Display Dimensions</div>
              <div className="kv-value mono tabular">
                {controlStatus.displayWidth && controlStatus.displayHeight
                  ? `${controlStatus.displayWidth}×${controlStatus.displayHeight}`
                  : "—"}
              </div>
            </div>
          </div>
        </CollapsibleSection>

        <CollapsibleSection title="Recent Stream & Engine Logs" defaultOpen={true}>
          <div className="engine-log-box mono" style={{ marginTop: 12 }}>
            {mirror.recentLogs.length === 0
              ? "No engine logs recorded in this session."
              : mirror.recentLogs.join("\n")}
          </div>
        </CollapsibleSection>

        <CollapsibleSection title="Developer Loopback Companion Test" defaultOpen={false}>
          <div style={{ paddingTop: 12, display: "flex", flexDirection: "column", gap: 10 }}>
            <p className="card-desc">
              Connect to a local mock companion TCP process on 127.0.0.1 for protocol verification.
            </p>
            <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
              <div style={{ width: 150 }}>
                <GlassInput
                  mono
                  type="number"
                  min={1024}
                  max={65535}
                  value={loopbackPort}
                  onChange={(e) => setLoopbackPort(e.target.value)}
                />
              </div>
              <GlassButton
                variant="secondary"
                disabled={busy || session.phase === "connected"}
                icon={<TerminalSquare size={15} />}
                onClick={() =>
                  onBeginDirectConnection("127.0.0.1", Number(loopbackPort) || 38271)
                }
              >
                Connect Mock Loopback
              </GlassButton>
            </div>
          </div>
        </CollapsibleSection>
      </div>
    </>
  );
}
