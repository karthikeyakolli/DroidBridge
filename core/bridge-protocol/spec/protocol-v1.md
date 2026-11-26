# DroidBridge Wire Protocol v1.0

## Transport (Phase 1)

- **Physical link**: USB via Android Debug Bridge (`adb forward tcp:<localPort> tcp:<companionPort>`).
- **Companion listener**: `127.0.0.1:38271` (loopback only on Android; never bound to `0.0.0.0` in Phase 1).
- **Framing**: UTF-8 newline-delimited JSON (`NDJSON`), one complete JSON object per `\n`-terminated line.
- **Max frame size**: `65536` bytes (`64 KiB`).
- **Timeouts**:
  - TCP connect timeout: `5000 ms`
  - Request/response read timeout: `5000 ms`
  - Pairing code TTL: `180 s` (ephemeral, RAM-only)
  - Max failed auth attempts per session: `5`

## Envelope Format

Every message uses a common JSON envelope:

```json
{
  "version": "1.0",
  "type": "HELLO",
  "requestId": "uuid-or-id",
  "timestampMs": 1764181680000,
  "payload": {}
}
```

### Versioning Rules

- Major version must equal `1` (`1.x`).
- Unknown or incompatible major versions MUST yield an `ERROR` frame with `code: "UNSUPPORTED_VERSION"`.

## Message Sequence

1. Desktop opens TCP connection to `127.0.0.1:<localPort>`.
2. Desktop sends `HELLO` (`HelloRequestPayload`).
3. Android replies with `HELLO` (`HelloResponsePayload`) sharing the same `requestId`, advertising `sessionId`, `requiresAuth: true`, `codeExpiresAtMs`, and `maxAuthAttempts`.
4. User reads the 6-digit ephemeral pairing code displayed in DroidBridge Mobile and enters it on Desktop.
5. Desktop sends `AUTH_REQUEST` (`AuthRequestPayload`).
6. Android validates:
   - Session is active and code is not expired (`AUTH_EXPIRED` if expired).
   - Failed attempts < `maxAuthAttempts` (`AUTH_LOCKED` if locked).
   - Constant-time / exact match against active in-memory pairing code (`AUTH_FAILED` with `remainingAttempts` if mismatch).
7. On success, Android sends `AUTH_SUCCESS` (`AuthSuccessPayload`) and marks the socket authenticated.
8. Desktop may send `GET_DEVICE_STATUS` -> receives `DEVICE_STATUS`, and `PING` -> receives `PONG`.
9. Unauthenticated requests other than `HELLO`, `AUTH_REQUEST`, `PING`, or `DISCONNECT` MUST return `ERROR` (`AUTH_REQUIRED`).
10. On disconnect, Desktop sends `DISCONNECT`, closes the socket, and removes the temporary ADB port forward (`adb -s <serial> forward --remove tcp:<localPort>`).

## Security & Privacy Guarantees (Phase 1)

- Pairing codes are generated via cryptographic RNG (`SecureRandom` on Android) and held strictly in RAM.
- No pairing codes or session secrets are persisted to disk, `SharedPreferences`, `DataStore`, or desktop configuration files.
- All ADB invocations use argument arrays without shell interpolation.
