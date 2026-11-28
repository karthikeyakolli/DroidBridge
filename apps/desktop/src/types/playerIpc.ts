export const PLAYER_IPC_PROTOCOL_VERSION = 1;

export type PlayerLifecyclePhase = "closed" | "starting" | "running" | "error";

export interface PlayerManagerStatus {
  phase: PlayerLifecyclePhase;
  windowOpen: boolean;
  sessionId: string | null;
  deviceSerial: string | null;
  wsPort: number | null;
  fullscreen: boolean;
  alwaysOnTop: boolean;
  lastError: string | null;
  lastFps: number;
  renderedFrames: number;
}

export type DashboardToPlayerCommandKind =
  | "PLAYER_START"
  | "PLAYER_CLOSE"
  | "PLAYER_RESTART"
  | "PLAYER_FULLSCREEN"
  | "PLAYER_EXIT_FULLSCREEN"
  | "PLAYER_SET_QUALITY"
  | "PLAYER_SET_OVERLAY_VISIBILITY"
  | "PLAYER_SET_OVERLAY_OPACITY"
  | "PLAYER_SELECT_PROFILE"
  | "PLAYER_SESSION_AVAILABLE"
  | "PLAYER_SESSION_ENDED";

export type PlayerToDashboardEventKind =
  | "PLAYER_READY"
  | "PLAYER_CLOSED"
  | "PLAYER_ERROR"
  | "PLAYER_STATUS"
  | "PLAYER_RENDERING_STATUS"
  | "PLAYER_FPS_REPORT"
  | "PLAYER_PROFILE_CHANGED"
  | "PLAYER_INPUT_EVENT";

export interface DashboardToPlayerMessage {
  version: number;
  messageId: string;
  sessionId: string;
  kind: DashboardToPlayerCommandKind;
  timestampMs: number;
  payload: Record<string, unknown>;
}

export interface PlayerToDashboardMessage {
  version: number;
  messageId: string;
  sessionId: string;
  kind: PlayerToDashboardEventKind;
  timestampMs: number;
  payload: Record<string, unknown>;
}

export function createPlayerEvent(
  kind: PlayerToDashboardEventKind,
  sessionId: string,
  payload: Record<string, unknown> = {},
): PlayerToDashboardMessage {
  return {
    version: PLAYER_IPC_PROTOCOL_VERSION,
    messageId: `p2d-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
    sessionId: sessionId || "none",
    kind,
    timestampMs: Date.now(),
    payload,
  };
}

export function isValidDashboardCommand(
  msg: unknown,
): msg is DashboardToPlayerMessage {
  if (!msg || typeof msg !== "object") return false;
  const m = msg as Partial<DashboardToPlayerMessage>;
  return (
    m.version === PLAYER_IPC_PROTOCOL_VERSION &&
    typeof m.messageId === "string" &&
    m.messageId.trim().length > 0 &&
    typeof m.sessionId === "string" &&
    m.sessionId.trim().length > 0 &&
    typeof m.kind === "string"
  );
}
