// An app page's side of its bridge: calls go to the app host (pikko-app) as
// JSON strings through the one `pikko` message handler and come back as a
// Reply. Same wire as the shell's bridge (bridge.ts), with the app's own
// call types (gen/apps).
import type { AppCall } from "../gen/apps/AppCall";
import type { AppEnvelope } from "../gen/apps/AppEnvelope";
import type { Reply } from "../gen/Reply";

interface PikkoHandler {
  postMessage(message: string): Promise<unknown>;
}

declare global {
  interface Window {
    webkit?: { messageHandlers?: { pikko?: PikkoHandler } };
  }
}

let nextId = 1;

/** Asks the host; resolves with the reply's `ok`, rejects with its `err`. */
export async function appCall(c: AppCall): Promise<unknown> {
  const handler = window.webkit?.messageHandlers?.pikko;
  if (!handler) {
    throw new Error("Not running inside Pikko's app host.");
  }
  const envelope: AppEnvelope = { id: nextId, body: c };
  nextId = nextId >= 0xffffffff ? 1 : nextId + 1;
  const reply = (await handler.postMessage(JSON.stringify(envelope))) as Reply;
  if (reply.err !== null && reply.err !== undefined) {
    throw new Error(reply.err);
  }
  return reply.ok;
}
