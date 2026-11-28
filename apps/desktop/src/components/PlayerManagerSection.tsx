/**
 * PlayerManagerSection — appears in MirrorView's sidebar.
 * Shows player status (Running / Closed / Starting / Error), live FPS from
 * the Player window, and Open / Close / Restart / Fullscreen controls.
 * Does NOT modify the streaming pipeline.
 */
import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ExternalLink, Maximize2, Minimize2, RotateCw, Square } from "lucide-react";
import type { MirrorSessionInfo } from "@droidbridge/shared-types";
import { GlassButton, StatusIndicator } from "./ui";
import { bridgeApi, isTauriRuntime } from "../types/ipc";
import type { PlayerLifecyclePhase, PlayerToDashboardMessage } from "../types/playerIpc";

interface PlayerManagerSectionProps {
  mirror: MirrorSessionInfo;
}

export function PlayerManagerSection({ mirror }: PlayerManagerSectionProps) {
  const [phase, setPhase] = useState<PlayerLifecyclePhase>("closed");
  const [fullscreen, setFullscreen] = useState(false);
  const [playerFps, setPlayerFps] = useState<number>(0);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refreshStatus = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const st = await bridgeApi.getPlayerManagerStatus();
      setPhase((prev) => (prev === "starting" && st.phase === "closed" ? prev : st.phase));
      setFullscreen(st.fullscreen);
      setPlayerFps(st.lastFps);
      setErrorMsg(st.lastError);
    } catch {
      /* ignore */
    }
  }, []);

  // Poll player manager status every 2 s
  useEffect(() => {
    if (!isTauriRuntime()) return;
    void refreshStatus();
    const timer = setInterval(() => void refreshStatus(), 2000);
    return () => clearInterval(timer);
  }, [refreshStatus]);

  // Listen to typed Player -> Dashboard IPC events
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    void listen<PlayerToDashboardMessage>("player://event", (ev) => {
      const msg = ev.payload;
      if (!msg || typeof msg.kind !== "string") return;
      switch (msg.kind) {
        case "PLAYER_READY":
          setPhase("running");
          setErrorMsg(null);
          break;
        case "PLAYER_CLOSED":
          setPhase("closed");
          setFullscreen(false);
          setPlayerFps(0);
          break;
        case "PLAYER_ERROR":
          setPhase("error");
          if (typeof msg.payload?.error === "string") {
            setErrorMsg(msg.payload.error);
          }
          break;
        case "PLAYER_FPS_REPORT":
          if (typeof msg.payload?.fps === "number") {
            setPlayerFps(msg.payload.fps);
          }
          break;
        default:
          break;
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  const handleOpen = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setBusy(true);
    setPhase("starting");
    setErrorMsg(null);
    try {
      await bridgeApi.openPlayerWindow();
      setPhase("running");
    } catch (err) {
      setPhase("error");
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, []);

  const handleClose = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setBusy(true);
    try {
      await bridgeApi.closePlayerWindow();
      setPhase("closed");
      setFullscreen(false);
    } catch {
      /* ignore */
    } finally {
      setBusy(false);
    }
  }, []);

  const handleRestart = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setBusy(true);
    setPhase("starting");
    try {
      await bridgeApi.closePlayerWindow();
      await new Promise((r) => setTimeout(r, 400));
      await bridgeApi.openPlayerWindow();
      setPhase("running");
    } catch (err) {
      setPhase("error");
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, []);

  const handleToggleFullscreen = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const next = !fullscreen;
    await bridgeApi.setPlayerFullscreen(next).catch(() => {});
    setFullscreen(next);
  }, [fullscreen]);

  const statusTone =
    phase === "running"
      ? "ok"
      : phase === "starting"
        ? "warn"
        : phase === "error"
          ? "err"
          : "idle";

  const statusLabel =
    phase === "running"
      ? "Running"
      : phase === "starting"
        ? "Starting…"
        : phase === "error"
          ? "Error"
          : "Closed";

  const isStreaming =
    mirror.phase === "streaming" || mirror.phase === "receiving_video";

  return (
    <div className="player-manager-section">
      <div className="player-manager-status">
        <StatusIndicator tone={statusTone} showDot label="Player" />
        <span className="player-manager-status-label">{statusLabel}</span>
        {isStreaming && phase === "running" && (
          <StatusIndicator
            tone="ok"
            label={`ws:${mirror.wsPort ?? "—"} · ${playerFps} FPS`}
            mono
          />
        )}
      </div>

      {mirror.deviceSerial && (
        <div className="card-desc" style={{ fontSize: 11.5 }}>
          Device: <span className="mono">{mirror.deviceSerial}</span>
        </div>
      )}

      {errorMsg && (
        <div className="card-desc" style={{ fontSize: 11.5, color: "#f87171" }}>
          {errorMsg}
        </div>
      )}

      <div className="player-manager-actions">
        {phase !== "running" ? (
          <GlassButton
            variant="primary"
            icon={<ExternalLink size={14} />}
            disabled={busy || mirror.wsPort === null}
            onClick={() => void handleOpen()}
          >
            Open Player
          </GlassButton>
        ) : (
          <>
            <GlassButton
              variant="secondary"
              icon={fullscreen ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
              disabled={busy}
              onClick={() => void handleToggleFullscreen()}
            >
              {fullscreen ? "Exit Fullscreen" : "Fullscreen"}
            </GlassButton>
            <GlassButton
              variant="secondary"
              icon={<RotateCw size={14} />}
              disabled={busy}
              onClick={() => void handleRestart()}
            >
              Restart
            </GlassButton>
            <GlassButton
              variant="secondary"
              icon={<Square size={14} />}
              disabled={busy}
              onClick={() => void handleClose()}
            >
              Close Player
            </GlassButton>
          </>
        )}
      </div>

      {mirror.wsPort === null && (
        <p className="card-desc" style={{ fontSize: 11, opacity: 0.5 }}>
          Start a streaming session first to enable the Player.
        </p>
      )}
    </div>
  );
}
