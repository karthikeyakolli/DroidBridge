import test from "node:test";
import assert from "node:assert/strict";
import { createPlayerEvent, isValidDashboardCommand } from "./playerIpc.ts";

test("isValidDashboardCommand validates version, messageId, sessionId, and kind", () => {
  assert.equal(
    isValidDashboardCommand({
      version: 1,
      messageId: "m-1",
      sessionId: "s-1",
      kind: "PLAYER_SESSION_AVAILABLE",
      timestampMs: 123,
      payload: { wsPort: 50000 },
    }),
    true,
  );

  assert.equal(
    isValidDashboardCommand({
      version: 99,
      messageId: "m-1",
      sessionId: "s-1",
      kind: "PLAYER_START",
      timestampMs: 123,
      payload: {},
    }),
    false,
  );

  assert.equal(
    isValidDashboardCommand({
      version: 1,
      messageId: "  ",
      sessionId: "s-1",
      kind: "PLAYER_START",
      timestampMs: 123,
      payload: {},
    }),
    false,
  );
});

test("createPlayerEvent populates version 1 and fallback sessionId", () => {
  const ev = createPlayerEvent("PLAYER_READY", "", { wsPort: 55001 });
  assert.equal(ev.version, 1);
  assert.equal(ev.sessionId, "none");
  assert.equal(ev.kind, "PLAYER_READY");
  assert.ok(ev.messageId.startsWith("p2d-"));
});
