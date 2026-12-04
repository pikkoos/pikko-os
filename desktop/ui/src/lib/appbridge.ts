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

declare global {
  interface Window {
    __pikko?: { onEvent(e: string): void };
  }
}

const hostListeners = new Set<(event: unknown) => void>();

/** Calls `cb` with each event the host pushes (the event's JSON, parsed and
 * never evaluated); returns a function that stops it. */
export function onHostEvent(cb: (event: unknown) => void): () => void {
  hostListeners.add(cb);
  return () => {
    hostListeners.delete(cb);
  };
}

window.__pikko = {
  onEvent(text: string) {
    let event: unknown;
    try {
      event = JSON.parse(text);
    } catch {
      return;
    }
    for (const cb of [...hostListeners]) cb(event);
  },
};

/** Calls `cb` with the id of each item chosen from this app's menu in the
 * menu bar (`{"event":"menu","data":{"item":…}}`). The id is one the app's
 * own menu model has; the page does what the same key would do, and ignores
 * any id it doesn't know. Returns a function that stops it. */
export function onAppMenu(cb: (item: string) => void): () => void {
  return onHostEvent((e) => {
    const ev = e as { event?: unknown; data?: { item?: unknown } } | null;
    if (ev?.event === "menu" && typeof ev.data?.item === "string") cb(ev.data.item);
  });
}
