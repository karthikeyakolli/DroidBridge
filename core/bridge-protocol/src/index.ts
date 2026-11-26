import {
  PROTOCOL_VERSION,
  type DeviceStatusPayload,
} from "@droidbridge/shared-types";

export const MAX_MESSAGE_BYTES = 65536;

export type ProtocolErrorCode =
  | "UNSUPPORTED_VERSION"
  | "INVALID_MESSAGE"
  | "AUTH_REQUIRED"
  | "AUTH_FAILED"
  | "AUTH_EXPIRED"
  | "AUTH_LOCKED"
  | "SESSION_NOT_ACTIVE"
  | "INTERNAL_ERROR";

export interface HelloRequestPayload {
  clientName: string;
  clientVersion: string;
  platform: string;
  supportedVersions: string[];
}

export interface HelloResponsePayload {
  deviceName: string;
  companionVersion: string;
  protocolVersion: string;
  requiresAuth: boolean;
  sessionId: string;
  codeExpiresAtMs: number;
  maxAuthAttempts: number;
}

export interface AuthRequestPayload {
  pairingCode: string;
  clientName: string;
  transport?: "usb-adb" | "wifi-adb";
}

export interface SessionSyncPayload {
  transport: "usb-adb" | "wifi-adb";
  mirrorActive: boolean;
  controlActive: boolean;
  deviceSerial?: string;
}

export interface AuthSuccessPayload {
  sessionId: string;
  authenticatedAtMs: number;
  deviceName: string;
}

export interface GetDeviceStatusPayload {
  includeBattery: boolean;
  includeOrientation: boolean;
}

export interface PingPayload {
  sentAtMs: number;
}

export interface PongPayload {
  sentAtMs: number;
  receivedAtMs: number;
}

export interface DisconnectPayload {
  reason: string;
}

export interface ErrorPayload {
  code: ProtocolErrorCode;
  message: string;
  retryable: boolean;
  remainingAttempts?: number;
}

export interface ProtocolEnvelope<TType extends string, TPayload> {
  version: string;
  type: TType;
  requestId: string;
  timestampMs: number;
  payload: TPayload;
}

export interface BridgePayloadMap {
  HELLO: HelloRequestPayload | HelloResponsePayload;
  AUTH_REQUEST: AuthRequestPayload;
  AUTH_SUCCESS: AuthSuccessPayload;
  GET_DEVICE_STATUS: GetDeviceStatusPayload;
  DEVICE_STATUS: DeviceStatusPayload;
  SESSION_SYNC: SessionSyncPayload;
  PING: PingPayload;
  PONG: PongPayload;
  DISCONNECT: DisconnectPayload;
  ERROR: ErrorPayload;
}

export type BridgeMessageType = keyof BridgePayloadMap;

export type BridgeMessage = {
  [K in BridgeMessageType]: ProtocolEnvelope<K, BridgePayloadMap[K]>;
}[BridgeMessageType];

export function createEnvelope<TType extends BridgeMessageType>(
  type: TType,
  requestId: string,
  payload: BridgePayloadMap[TType],
  timestampMs = Date.now(),
): ProtocolEnvelope<TType, BridgePayloadMap[TType]> {
  return {
    version: PROTOCOL_VERSION,
    type,
    requestId,
    timestampMs,
    payload,
  };
}

export function encodeNdjsonLine(message: BridgeMessage): string {
  const line = `${JSON.stringify(message)}\n`;
  if (Buffer.byteLength(line, "utf8") > MAX_MESSAGE_BYTES) {
    throw new Error(`Protocol message exceeds ${MAX_MESSAGE_BYTES} bytes`);
  }
  return line;
}

export function isCompatibleVersion(version: string): boolean {
  const [major] = version.split(".");
  const [expectedMajor] = PROTOCOL_VERSION.split(".");
  return major === expectedMajor;
}

export function decodeNdjsonLine(rawLine: string): BridgeMessage {
  const trimmed = rawLine.trim();
  if (!trimmed) {
    throw new Error("Empty protocol frame");
  }
  if (Buffer.byteLength(trimmed, "utf8") > MAX_MESSAGE_BYTES) {
    throw new Error(`Incoming protocol frame exceeds ${MAX_MESSAGE_BYTES} bytes`);
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(trimmed);
  } catch (err) {
    throw new Error(`Invalid JSON frame: ${(err as Error).message}`);
  }

  if (typeof parsed !== "object" || parsed === null) {
    throw new Error("Protocol frame must be a JSON object");
  }

  const candidate = parsed as Record<string, unknown>;
  if (typeof candidate.version !== "string" || !candidate.version) {
    throw new Error("Missing protocol version");
  }
  if (!isCompatibleVersion(candidate.version)) {
    throw new Error(`Unsupported protocol version: ${candidate.version}`);
  }
  if (typeof candidate.type !== "string" || !candidate.type) {
    throw new Error("Missing message type");
  }
  if (typeof candidate.requestId !== "string" || !candidate.requestId) {
    throw new Error("Missing requestId");
  }
  if (typeof candidate.timestampMs !== "number" || !Number.isFinite(candidate.timestampMs)) {
    throw new Error("Missing or invalid timestampMs");
  }
  if (typeof candidate.payload !== "object" || candidate.payload === null) {
    throw new Error("Missing message payload");
  }

  const validTypes = new Set([
    "HELLO",
    "AUTH_REQUEST",
    "AUTH_SUCCESS",
    "GET_DEVICE_STATUS",
    "DEVICE_STATUS",
    "SESSION_SYNC",
    "PING",
    "PONG",
    "DISCONNECT",
    "ERROR",
  ]);
  if (!validTypes.has(candidate.type)) {
    throw new Error(`Unknown message type: ${candidate.type}`);
  }

  return candidate as unknown as BridgeMessage;
}
