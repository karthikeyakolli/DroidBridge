import { DEFAULT_COMPANION_PORT } from "@droidbridge/shared-types";
import { startMockCompanionServer } from "./mock-companion.ts";

const args = process.argv.slice(2);
const portFlagIdx = args.indexOf("--port");
const codeFlagIdx = args.indexOf("--code");

const port =
  portFlagIdx !== -1 && args[portFlagIdx + 1]
    ? Number(args[portFlagIdx + 1])
    : DEFAULT_COMPANION_PORT;
const pairingCode =
  codeFlagIdx !== -1 && args[codeFlagIdx + 1] ? args[codeFlagIdx + 1] : undefined;

const handle = await startMockCompanionServer({ port, pairingCode });
console.log(
  `[DroidBridge Mock Companion] Listening on ${handle.host}:${handle.port}`,
);
console.log(`[DroidBridge Mock Companion] Pairing code: ${handle.pairingCode}`);
console.log(`[DroidBridge Mock Companion] Session ID:   ${handle.sessionId}`);
console.log("Press Ctrl+C to stop.");

process.on("SIGINT", async () => {
  await handle.close();
  process.exit(0);
});
