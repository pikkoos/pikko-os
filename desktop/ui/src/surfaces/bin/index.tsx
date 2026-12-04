// The Bin window (board: Main, design 9.2.2): a normal window titled
// "Bin", opened by the desktop's Bin icon or the command bar's Empty Bin.
// - "Moved by Pikko: undo works for 7 days": the files Pikko's assistant
//   moved, each with Put back (one `agent_undo` for that change's id, as
//   the host listed it; a second click sends nothing more). When putting
//   it back asks first, the question goes to the dock (approvals are
//   answered there only) and this page says so.
// - What is in the Bin, newest first, each with Restore (by the token the
//   host issued with the latest list). Items binned since Pikko first
//   started say when they are deleted for good (after 30 days); older
//   ones stay until the Bin is emptied.
// - Empty Bin asks first, in the host's count and these exact words, with
//   Delete forever and Keep them: Delete forever takes a click only a
//   moment after the question shows; Keep them, which has the keyboard,
//   works at once, as Esc does; and one Delete forever is sent per question
//   (a click counts only when the press started on the question). The list stays in
//   view behind it: nothing hidden. Opened with `?ask=empty` (the command
//   bar's Empty Bin), it asks at once.
// Names, folders and summaries are outside text: text nodes only.
import { render } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "./bin.css";
import { call, on } from "../../lib/bridge";
import type { AgentCard } from "../../gen/AgentCard";
import type { BinEmptyAsk } from "../../gen/BinEmptyAsk";
import type { BinItem } from "../../gen/BinItem";
import type { MovedItem } from "../../gen/MovedItem";
import { Button } from "../../lib/components/Button";

/** How long the question is up before its buttons take a click. */
const ARM_MS = 600;
const MOVED_TITLE = "Moved by Pikko: undo works for 7 days";
const NOT_RUNNING = "Pikko's assistant isn't running.";
const TOO_OLD = "Update Pikko's assistant to undo this.";
export const ON_DOCK = "Answer on the dock.";

/** Empty Bin's question, in the exact words. */
export function emptyQuestion(n: number): string {
  return `Delete ${n} ${n === 1 ? "item" : "items"} forever? Snapshots don't cover the bin, so this can't be undone.`;
}

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** What Put back's answer (agentd's card) says. */
function undoWords(ok: unknown): string {
  const card = ok as AgentCard | null;
  switch (card?.kind) {
    case "done":
    case "refused":
    case "error":
      return card.message;
    case "assistant_off":
      return NOT_RUNNING;
    case "assistant_too_old":
      return TOO_OLD;
    case "needs_approval":
      return ON_DOCK;
    default:
      return "";
  }
}

function goes(item: BinItem): string {
  if (item.goes_in_days === null) return "Kept until you empty the Bin";
  if (item.goes_in_days <= 1) return "Deleted for good within a day";
  return `Deleted for good in ${item.goes_in_days} days`;
}

function Bin() {
  const [items, setItems] = useState<BinItem[]>([]);
  const [moved, setMoved] = useState<MovedItem[]>([]);
  const [notice, setNotice] = useState("");
  /** The question's count while it is asked. */
  const [asking, setAsking] = useState<number | null>(null);
  const [armed, setArmed] = useState(false);
  const [busy, setBusy] = useState<Set<string>>(new Set());
  const sent = useRef(new Set<string>());
  const askSent = useRef(false);
  /** Which question a press started on (each one shown is counted), so a
   * click that began before it showed never counts as Delete forever. */
  const question = useRef(0);
  const pressed = useRef<number | null>(null);
  const keepRef = useRef<HTMLButtonElement>(null);
  const emptyRef = useRef<HTMLButtonElement>(null);
  /** The question was showing (its closing gives Empty Bin the focus back). */
  const wasAsking = useRef(false);
  const askingRef = useRef(false);

  /** The question closes; asked (not only shown), the host is told it is
   * over by listing the Bin again, so no confirm can follow it. */
  const keep = (answered = false) => {
    const wasAsked = askingRef.current;
    askingRef.current = false;
    setAsking(null);
    if (wasAsked && !answered) void call({ call: "bin_list" }).catch(() => undefined);
  };

  const askEmpty = () => {
    if (askingRef.current) return;
    askingRef.current = true;
    setNotice("");
    call({ call: "bin_empty_request" }).then(
      (ok) => {
        const n = (ok as BinEmptyAsk | null)?.count ?? 0;
        askSent.current = false;
        setAsking(n);
      },
      (e: unknown) => {
        askingRef.current = false;
        setNotice(message(e));
      },
    );
  };

  useEffect(() => {
    const offs = [
      on("bin", (d) => {
        setItems(d.items);
        setMoved(d.moved);
      }),
    ];
    call({ call: "surface_ready" }).catch(() => undefined);
    if (new URLSearchParams(window.location.search).get("ask") === "empty") askEmpty();
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape" && askingRef.current) {
        e.preventDefault();
        keep();
      }
    };
    document.addEventListener("keydown", escape);
    return () => {
      offs.forEach((off) => off());
      document.removeEventListener("keydown", escape);
    };
  }, []);

  // The question: Keep them has the keyboard; Delete forever arms a moment later.
  useLayoutEffect(() => {
    setArmed(false);
    if (asking === null) {
      // The question closed: the focus is back where it was asked from.
      if (wasAsking.current) emptyRef.current?.focus();
      wasAsking.current = false;
      return;
    }
    wasAsking.current = true;
    question.current += 1;
    pressed.current = null;
    keepRef.current?.focus();
    const t = window.setTimeout(() => setArmed(true), ARM_MS);
    return () => window.clearTimeout(t);
  }, [asking]);

  /** Armed, once, and (for a pointer) pressed on this question. */
  const deleteForever = (e: MouseEvent) => {
    if (!armed || askSent.current) return;
    if (e.detail > 0 && pressed.current !== question.current) return;
    askSent.current = true;
    call({ call: "bin_empty_confirm" }).then(
      (ok) => {
        keep(true);
        const n = typeof ok === "number" ? ok : 0;
        setNotice(n === 1 ? "Deleted 1 item for good." : `Deleted ${n} items for good.`);
      },
      (e: unknown) => {
        keep(true);
        setNotice(message(e));
      },
    );
  };

  const working = (k: string, on: boolean) =>
    setBusy((b) => {
      const n = new Set(b);
      if (on) n.add(k);
      else n.delete(k);
      return n;
    });

  /** One call per click for key `k`; its answer (or refusal) is said. */
  const once = (k: string, p: () => Promise<unknown>, words: (ok: unknown) => string) => {
    if (sent.current.has(k)) return;
    sent.current.add(k);
    working(k, true);
    setNotice("");
    p().then(
      (ok) => {
        working(k, false);
        setNotice(words(ok));
      },
      (e: unknown) => {
        working(k, false);
        sent.current.delete(k);
        setNotice(message(e));
      },
    );
  };

  const putBack = (m: MovedItem) =>
    once(`undo:${m.change_id}`, () => call({ call: "agent_undo", args: { change_id: m.change_id } }), undoWords);

  const restore = (item: BinItem) =>
    once(`restore:${item.token}`, () => call({ call: "bin_restore", args: { token: item.token } }), () => "");

  return (
    <>
      <main class="bin" aria-labelledby="bin-title" inert={asking !== null}>
        <header class="top">
          <h1 id="bin-title">Bin</h1>
          <button type="button" class="btn" ref={emptyRef} disabled={items.length === 0} onClick={askEmpty}>
            Empty Bin
          </button>
        </header>
        {moved.length > 0 && (
          <section class="group" aria-labelledby="moved-title">
            <h2 id="moved-title">{MOVED_TITLE}</h2>
            <ul class="rows">
              {moved.map((m) => (
                <li key={m.change_id} class="row">
                  <div class="what">
                    <span class="name" dir="auto">
                      {m.summary}
                    </span>
                    <span class="detail">{m.when}</span>
                  </div>
                  <Button busy={busy.has(`undo:${m.change_id}`)} onClick={() => putBack(m)}>
                    Put back
                  </Button>
                </li>
              ))}
            </ul>
          </section>
        )}
        <section class="group items" aria-labelledby="items-title">
          <h2 id="items-title">In the Bin</h2>
          {items.length === 0 ? (
            <p class="empty">The Bin is empty.</p>
          ) : (
            <ul class="rows">
              {items.map((item) => (
                <li key={item.token} class="row">
                  <div class="what">
                    <span class="name" dir="auto">
                      {item.name}
                    </span>
                    <span class="detail" dir="auto">
                      {[item.place, item.deleted].filter(Boolean).join(" · ")}
                    </span>
                    <span class="detail goes">{goes(item)}</span>
                  </div>
                  <Button busy={busy.has(`restore:${item.token}`)} onClick={() => restore(item)}>
                    Restore
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </section>
        <p class="notice" role="status">
          {notice}
        </p>
      </main>
      {asking !== null && (
        <div
          class="veil"
          onPointerDown={(e) => {
            if (e.target === e.currentTarget) keep();
          }}
        >
          <div
            class="ask"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="ask-text"
            onPointerDown={() => {
              pressed.current = question.current;
            }}
          >
            <p id="ask-text" class="ask-text">
              {emptyQuestion(asking)}
            </p>
            <div class="actions">
              <Button
                primary
                busy={!armed}
                class={armed ? "danger" : "danger arming"}
                onClick={deleteForever}
              >
                Delete forever
              </Button>
              <Button btnRef={keepRef} onClick={() => keep()}>
                Keep them
              </Button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}

const root = document.getElementById("root");
if (root) render(<Bin />, root);
