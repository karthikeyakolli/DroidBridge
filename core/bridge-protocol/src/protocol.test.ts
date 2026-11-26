import test from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import { readFileSync } from "node:fs";
import {
  createEnvelope,
  decodeNdjsonLine,
  encodeNdjsonLine,
  type BridgeMessage,
  type ErrorPayload,
} from "./index.ts";
import { startMockCompanionServer } from "./mock-companion.ts";

test("encodes and decodes canonical protocol fixtures", () => {
  const fixturesRaw = readFileSync(
    new URL("../fixtures/messages.json", import.meta.url),
    "utf8",
  );
  const fixtures = JSON.parse(fixturesRaw) as BridgeMessage[];
  assert.ok(fixtures.length >= 6);

  for (const fixture of fixtures) {
    const encoded = encodeNdjsonLine(fixture);
    assert.ok(encoded.endsWith("\n"));
    const decoded = decodeNdjsonLine(encoded);
    assert.deepEqual(decoded, fixture);
  }
});

test("rejects incompatible major protocol versions and malformed lines", () => {
  assert.throws(
    () =>
      decodeNdjsonLine(
        JSON.stringify({
          version: "2.0",
          type: "PING",
          requestId: "req-1",
          timestampMs: 1000,
          payload: { sentAtMs: 1000 },
        }),
      ),
    /Unsupported protocol version/,
  );

  assert.throws(() => decodeNdjsonLine("not-json"), /Invalid JSON frame/);
});

async function sendAndReceive(
  socket: net.Socket,
  message: BridgeMessage,
): Promise<BridgeMessage> {
  return await new Promise((resolve, reject) => {
    let buffer = "";
    const onData = (chunk: Buffer) => {
      buffer += chunk.toString("utf8");
      const idx = buffer.indexOf("\n");
      if (idx !== -1) {
        cleanup();
        resolve(decodeNdjsonLine(buffer.slice(0, idx)));
      }
    };
    const onError = (err: Error) => {
      cleanup();
      reject(err);
    };
    const cleanup = () => {
      socket.off("data", onData);
      socket.off("error", onError);
    };
    socket.on("data", onData);
    socket.on("error", onError);
    socket.write(encodeNdjsonLine(message));
  });
}

test("mock companion enforces pairing code, attempt limits, status exchange, and disconnect", async () => {
  const companion = await startMockCompanionServer({
    port: 0,
    pairingCode: "482913",
    maxAttempts: 2,
  });

  const socket = net.createConnection({
    host: companion.host,
    port: companion.port,
  });
  await new Promise<void>((resolve) => socket.once("connect", resolve));

  try {
    const helloRes = await sendAndReceive(
      socket,
      createEnvelope("HELLO", "req-hello", {
        clientName: "Test Desktop",
        clientVersion: "0.1.0",
        platform: "windows",
        supportedVersions: ["1.0"],
      }),
    );
    assert.equal(helloRes.type, "HELLO");

    // Unauthenticated status request must fail
    const unauthStatus = await sendAndReceive(
      socket,
      createEnvelope("GET_DEVICE_STATUS", "req-unauth", {
        includeBattery: true,
        includeOrientation: true,
      }),
    );
    assert.equal(unauthStatus.type, "ERROR");
    assert.equal((unauthStatus.payload as ErrorPayload).code, "AUTH_REQUIRED");

    // Wrong code attempt 1
    const bad1 = await sendAndReceive(
      socket,
      createEnvelope("AUTH_REQUEST", "req-bad1", {
        pairingCode: "000000",
        clientName: "Test Desktop",
      }),
    );
    assert.equal(bad1.type, "ERROR");
    assert.equal((bad1.payload as ErrorPayload).code, "AUTH_FAILED");
    assert.equal((bad1.payload as ErrorPayload).remainingAttempts, 1);

    // Correct code on attempt 2
    const authOk = await sendAndReceive(
      socket,
      createEnvelope("AUTH_REQUEST", "req-auth-ok", {
        pairingCode: "482913",
        clientName: "Test Desktop",
      }),
    );
    assert.equal(authOk.type, "AUTH_SUCCESS");
    assert.equal(companion.getAuthenticatedClient(), "Test Desktop");

    // Status exchange
    const statusRes = await sendAndReceive(
      socket,
      createEnvelope("GET_DEVICE_STATUS", "req-status", {
        includeBattery: true,
        includeOrientation: true,
      }),
    );
    assert.equal(statusRes.type, "DEVICE_STATUS");

    // Ping/Pong
    const pongRes = await sendAndReceive(
      socket,
      createEnvelope("PING", "req-ping", { sentAtMs: Date.now() }),
    );
    assert.equal(pongRes.type, "PONG");

    // Disconnect
    socket.write(
      encodeNdjsonLine(
        createEnvelope("DISCONNECT", "req-bye", { reason: "user_disconnect" }),
      ),
    );
    await new Promise<void>((resolve) => socket.once("close", resolve));
    assert.equal(companion.getAuthenticatedClient(), null);
  } finally {
    socket.destroy();
    await companion.close();
  }
});

test("mock companion locks out after exceeding max attempts", async () => {
  const companion = await startMockCompanionServer({
    port: 0,
    pairingCode: "654321",
    maxAttempts: 2,
  });

  const socket = net.createConnection({
    host: companion.host,
    port: companion.port,
  });
  await new Promise<void>((resolve) => socket.once("connect", resolve));

  try {
    const bad1 = await sendAndReceive(
      socket,
      createEnvelope("AUTH_REQUEST", "r1", {
        pairingCode: "111111",
        clientName: "Desktop",
      }),
    );
    assert.equal((bad1.payload as ErrorPayload).code, "AUTH_FAILED");

    const bad2 = await sendAndReceive(
      socket,
      createEnvelope("AUTH_REQUEST", "r2", {
        pairingCode: "222222",
        clientName: "Desktop",
      }),
    );
    assert.equal((bad2.payload as ErrorPayload).code, "AUTH_LOCKED");

    // Even valid code is now rejected
    const locked = await sendAndReceive(
      socket,
      createEnvelope("AUTH_REQUEST", "r3", {
        pairingCode: "654321",
        clientName: "Desktop",
      }),
    );
    assert.equal(locked.type, "ERROR");
    assert.equal((locked.payload as ErrorPayload).code, "AUTH_LOCKED");
  } finally {
    socket.destroy();
    await companion.close();
  }
});

test("mock companion rejects expired pairing codes and allows clean reconnection", async () => {
  const expiredCompanion = await startMockCompanionServer({
    port: 0,
    pairingCode: "112233",
    codeTtlSeconds: -1,
  });

  const sock1 = net.createConnection({
    host: expiredCompanion.host,
    port: expiredCompanion.port,
  });
  await new Promise<void>((resolve) => sock1.once("connect", resolve));

  try {
    const expiredRes = await sendAndReceive(
      sock1,
      createEnvelope("AUTH_REQUEST", "r-exp", {
        pairingCode: "112233",
        clientName: "Desktop",
      }),
    );
    assert.equal(expiredRes.type, "ERROR");
    assert.equal((expiredRes.payload as ErrorPayload).code, "AUTH_EXPIRED");
  } finally {
    sock1.destroy();
    await expiredCompanion.close();
  }

  // Reconnection across two sequential client connections to a fresh session
  const companion = await startMockCompanionServer({
    port: 0,
    pairingCode: "778899",
  });
  try {
    for (const reqSuffix of ["first", "second"]) {
      const sock = net.createConnection({
        host: companion.host,
        port: companion.port,
      });
      await new Promise<void>((resolve) => sock.once("connect", resolve));
      const auth = await sendAndReceive(
        sock,
        createEnvelope("AUTH_REQUEST", `r-${reqSuffix}`, {
          pairingCode: "778899",
          clientName: "Desktop",
        }),
      );
      assert.equal(auth.type, "AUTH_SUCCESS");
      sock.write(
        encodeNdjsonLine(
          createEnvelope("DISCONNECT", `bye-${reqSuffix}`, { reason: "reconnect_test" }),
        ),
      );
      await new Promise<void>((resolve) => sock.once("close", resolve));
      sock.destroy();
    }
    assert.equal(companion.getConnectionCount(), 2);
  } finally {
    await companion.close();
  }
});
