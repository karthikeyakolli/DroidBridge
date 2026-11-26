import net from "node:net";
import crypto from "node:crypto";
import {
  DEFAULT_COMPANION_PORT,
  MAX_AUTH_ATTEMPTS,
  PAIRING_CODE_TTL_SECONDS,
  PROTOCOL_VERSION,
  type DeviceStatusPayload,
} from "@droidbridge/shared-types";
import {
  createEnvelope,
  decodeNdjsonLine,
  encodeNdjsonLine,
  isCompatibleVersion,
  type AuthRequestPayload,
  type BridgeMessage,
  type DisconnectPayload,
  type HelloRequestPayload,
  type PingPayload,
} from "./index.ts";

export interface MockCompanionOptions {
  port?: number;
  host?: string;
  pairingCode?: string;
  codeTtlSeconds?: number;
  maxAttempts?: number;
  deviceName?: string;
  model?: string;
}

export interface MockCompanionHandle {
  port: number;
  host: string;
  pairingCode: string;
  sessionId: string;
  close: () => Promise<void>;
  getConnectionCount: () => number;
  getAuthenticatedClient: () => string | null;
}

export async function startMockCompanionServer(
  options: MockCompanionOptions = {},
): Promise<MockCompanionHandle> {
  const host = options.host ?? "127.0.0.1";
  const requestedPort = options.port ?? DEFAULT_COMPANION_PORT;
  const pairingCode =
    options.pairingCode ?? String(crypto.randomInt(100000, 999999));
  const ttlMs = (options.codeTtlSeconds ?? PAIRING_CODE_TTL_SECONDS) * 1000;
  const maxAttempts = options.maxAttempts ?? MAX_AUTH_ATTEMPTS;
  const sessionStartedAtMs = Date.now();
  const codeExpiresAtMs = sessionStartedAtMs + ttlMs;
  const sessionId = crypto.randomUUID();
  const deviceName = options.deviceName ?? "Pixel 8 Pro (Mock)";
  const model = options.model ?? "Pixel 8 Pro";

  let failedAttempts = 0;
  let authenticatedClient: string | null = null;
  let connectionCount = 0;
  const activeSockets = new Set<net.Socket>();

  const server = net.createServer((socket) => {
    connectionCount += 1;
    activeSockets.add(socket);
    let authenticated = false;
    let buffer = "";

    const sendMessage = (message: BridgeMessage) => {
      if (!socket.destroyed) {
        socket.write(encodeNdjsonLine(message));
      }
    };

    socket.on("data", (chunk) => {
      buffer += chunk.toString("utf8");
      while (true) {
        const newlineIndex = buffer.indexOf("\n");
        if (newlineIndex === -1) break;
        const line = buffer.slice(0, newlineIndex);
        buffer = buffer.slice(newlineIndex + 1);
        if (!line.trim()) continue;

        let incoming: BridgeMessage;
        try {
          incoming = decodeNdjsonLine(line);
        } catch (err) {
          sendMessage(
            createEnvelope("ERROR", "unknown", {
              code: "INVALID_MESSAGE",
              message: (err as Error).message,
              retryable: false,
            }),
          );
          continue;
        }

        if (!isCompatibleVersion(incoming.version)) {
          sendMessage(
            createEnvelope("ERROR", incoming.requestId, {
              code: "UNSUPPORTED_VERSION",
              message: `Unsupported version ${incoming.version}`,
              retryable: false,
            }),
          );
          continue;
        }

        switch (incoming.type) {
          case "HELLO": {
            const req = incoming.payload as HelloRequestPayload;
            if (
              req.supportedVersions &&
              !req.supportedVersions.some(isCompatibleVersion)
            ) {
              sendMessage(
                createEnvelope("ERROR", incoming.requestId, {
                  code: "UNSUPPORTED_VERSION",
                  message: "No compatible protocol version",
                  retryable: false,
                }),
              );
              break;
            }
            sendMessage(
              createEnvelope("HELLO", incoming.requestId, {
                deviceName,
                companionVersion: "0.1.0-mock",
                protocolVersion: PROTOCOL_VERSION,
                requiresAuth: true,
                sessionId,
                codeExpiresAtMs,
                maxAuthAttempts: maxAttempts,
              }),
            );
            break;
          }
          case "AUTH_REQUEST": {
            const req = incoming.payload as AuthRequestPayload;
            if (Date.now() > codeExpiresAtMs) {
              sendMessage(
                createEnvelope("ERROR", incoming.requestId, {
                  code: "AUTH_EXPIRED",
                  message: "Pairing code has expired. Start a new session.",
                  retryable: false,
                }),
              );
              break;
            }
            if (failedAttempts >= maxAttempts) {
              sendMessage(
                createEnvelope("ERROR", incoming.requestId, {
                  code: "AUTH_LOCKED",
                  message: "Too many failed pairing attempts.",
                  retryable: false,
                  remainingAttempts: 0,
                }),
              );
              break;
            }
            if (req.pairingCode.trim() !== pairingCode) {
              failedAttempts += 1;
              const remaining = Math.max(0, maxAttempts - failedAttempts);
              sendMessage(
                createEnvelope("ERROR", incoming.requestId, {
                  code: remaining === 0 ? "AUTH_LOCKED" : "AUTH_FAILED",
                  message:
                    remaining === 0
                      ? "Too many failed pairing attempts. Session locked."
                      : `Invalid pairing code (${remaining} attempts remaining).`,
                  retryable: remaining > 0,
                  remainingAttempts: remaining,
                }),
              );
              break;
            }
            authenticated = true;
            authenticatedClient = req.clientName || "DroidBridge Desktop";
            sendMessage(
              createEnvelope("AUTH_SUCCESS", incoming.requestId, {
                sessionId,
                authenticatedAtMs: Date.now(),
                deviceName,
              }),
            );
            break;
          }
          case "GET_DEVICE_STATUS": {
            if (!authenticated) {
              sendMessage(
                createEnvelope("ERROR", incoming.requestId, {
                  code: "AUTH_REQUIRED",
                  message: "Authenticate with pairing code first.",
                  retryable: true,
                }),
              );
              break;
            }
            const status: DeviceStatusPayload = {
              deviceName,
              manufacturer: "Google",
              model,
              androidVersion: "15",
              sdkInt: 35,
              companionVersion: "0.1.0-mock",
              battery: {
                levelPercent: 84,
                isCharging: true,
                chargeSource: "usb",
                temperatureCelsius: 31.4,
              },
              orientation: "portrait",
              sessionStartedAtMs,
              localEndpoint: `${host}:${requestedPort}`,
            };
            sendMessage(createEnvelope("DEVICE_STATUS", incoming.requestId, status));
            break;
          }
          case "PING": {
            const payload = incoming.payload as PingPayload;
            sendMessage(
              createEnvelope("PONG", incoming.requestId, {
                sentAtMs: payload.sentAtMs,
                receivedAtMs: Date.now(),
              }),
            );
            break;
          }
          case "DISCONNECT": {
            const _payload = incoming.payload as DisconnectPayload;
            authenticated = false;
            authenticatedClient = null;
            socket.end();
            break;
          }
          default: {
            sendMessage(
              createEnvelope("ERROR", incoming.requestId, {
                code: "INVALID_MESSAGE",
                message: `Unsupported request type: ${incoming.type}`,
                retryable: false,
              }),
            );
          }
        }
      }
    });

    socket.on("close", () => {
      activeSockets.delete(socket);
    });
  });

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(requestedPort, host, () => resolve());
  });

  const address = server.address() as net.AddressInfo;

  return {
    port: address.port,
    host,
    pairingCode,
    sessionId,
    getConnectionCount: () => connectionCount,
    getAuthenticatedClient: () => authenticatedClient,
    close: async () => {
      for (const s of activeSockets) {
        s.destroy();
      }
      await new Promise<void>((resolve) => server.close(() => resolve()));
    },
  };
}
