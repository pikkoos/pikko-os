// The dock, on the main screen: the ask bar (with suggestion chips while it
// is empty), the microphone, pinned apps and running apps, and above it the
// assistant's card: Working, Done (with Undo), Needs your OK (agentd's exact
// lists, its approve label and Not now), Refused, an error (Try again), or
// the assistant being off (Start it) or in safe mode (Check my settings).
//
// The host sends the dock's state (`dock`, `indicator`, `glass`) once this
// page is ready, and cards (`agent_card`) as agentd answers. Every name,
// title and word from agentd is outside text: text nodes only.
//
// Asks-first stays asks-first: one approve per click (a double-click or a
// second Enter sends nothing more; the host checks again), no "always
// allow", and Esc on an approval card is Not now.
//
// The surface reserves the dock's height at the bottom of the screen. While
// a card, the chips or a notice is shown it asks the host for room above
// the dock and takes clicks only on the dock and on what is shown.
//
// A Super tap (or the menu bar's "Ask to change") has the host give the
// dock the keyboard outright (`ask_bar_focus`). Until the page gives it
// back (`surface_release_keyboard`: Esc, or a click anywhere outside the
// dock and its card), the surface covers the screen with a clear layer
// that takes that click: windows can't take the keyboard while the dock
// holds it, and the host can't see clicks on them.
import { render, type Ref } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "./dock.css";
import { call, on } from "../../lib/bridge";
import type { AgentCard } from "../../gen/AgentCard";
import type { DockApp } from "../../gen/DockApp";
import type { IndicatorKind } from "../../gen/IndicatorKind";
import type { Rect } from "../../gen/Rect";
import { Button } from "../../lib/components/Button";
import { Card } from "../../lib/components/Card";
import { Chip } from "../../lib/components/Chip";

/** What the dock reserves (pikko_shell_core::dock::DOCK_HEIGHT). */
const DOCK_HEIGHT = 96;
/** The most room asked for while holding the keyboard (the host limits
 * it to the screen, below the menu bar). */
const ALL_THE_ROOM = 4096;
/** Room for the shadow above what is shown. */
const GUTTER = 16;
const NOTICE_MS = 4000;
const DEFAULT_PLACEHOLDER = "Ask your computer anything";
const CHIPS = ["Make the text bigger", "Free up space", "Pause the music"];
const ALREADY_ANSWERED = "You already answered this.";
const ALREADY_UNDONE = "That's already being put back.";

type Busy = "approve" | "undo" | "start" | null;
type Shown = { card: AgentCard; key: number };

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** This screen's dock glass slice, at the host's latest `glass` version. */
function glassUrl(version: number): string | null {
  const output = new URLSearchParams(location.search).get("output");
  if (!output || !/^[A-Za-z0-9_-]{1,64}$/.test(output)) return null;
  const url = `../glass/${output}/dock.png`;
  return version > 0 ? `${url}?v=${version}` : url;
}

function toRect(r: DOMRect): Rect {
  return {
    x: Math.floor(r.left),
    y: Math.floor(r.top),
    width: Math.max(0, Math.ceil(r.width)),
    height: Math.max(0, Math.ceil(r.height)),
  };
}

const TILES = ["sky", "coral", "peach", "mist"] as const;

/** An app's tile: its first letter on a colour picked from its name. */
function tile(name: string): { letter: string; tone: (typeof TILES)[number] } {
  const first = new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(name)[Symbol.iterator]().next();
  const letter = first.done ? "?" : first.value.segment.toLocaleUpperCase();
  let h = 0;
  for (const c of name) h = (h * 31 + (c.codePointAt(0) ?? 0)) >>> 0;
  return { letter, tone: TILES[h % TILES.length]! };
}

function Dock() {
  const [pinned, setPinned] = useState<DockApp[]>([]);
  const [running, setRunning] = useState<DockApp[]>([]);
  const [shown, setShown] = useState<Shown | null>(null);
  const [busy, setBusy] = useState<Busy>(null);
  const [note, setNote] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [placeholder, setPlaceholder] = useState(DEFAULT_PLACEHOLDER);
  const [text, setText] = useState("");
  const [askFocused, setAskFocused] = useState(false);
  const [glassVersion, setGlassVersion] = useState(0);
  /** The host gave the dock the keyboard; it must be given back. */
  const [engaged, setEngaged] = useState(false);
  const engagedRef = useRef(false);
  engagedRef.current = engaged;

  const inputRef = useRef<HTMLInputElement>(null);
  const dockRef = useRef<HTMLElement>(null);
  const overlayRef = useRef<HTMLDivElement>(null);
  const glassRef = useRef<HTMLDivElement>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const cardsRef = useRef<HTMLDivElement>(null);
  const lastAsk = useRef<string | null>(null);
  /** Approval ids answered and change ids undone from this page. */
  const sent = useRef(new Set<string>());
  const keyRef = useRef(0);
  const shownRef = useRef<Shown | null>(null);
  shownRef.current = shown;
  /** `busy` as of now, before the next render (a double-click's second
   * click comes before it). */
  const busyRef = useRef<Busy>(null);
  /** The next focus of the ask bar is the keyboard coming back (after a
   * card), not the user going there: no chips for it. */
  const quietFocus = useRef(false);

  const setBusyNow = (b: Busy) => {
    busyRef.current = b;
    setBusy(b);
  };

  const focusAsk = (chips: boolean) => {
    quietFocus.current = !chips;
    inputRef.current?.focus();
    quietFocus.current = false;
  };

  const show = (card: AgentCard | null) => {
    setBusyNow(null);
    setNote(null);
    setShown(card ? { card, key: ++keyRef.current } : null);
  };

  useEffect(() => {
    const offs = [
      on("dock", (d) => {
        setPinned(d.pinned);
        setRunning(d.running);
      }),
      on("agent_card", (c) => show(c)),
      on("indicator", (d) => {
        const kind: IndicatorKind = d.state.kind;
        // agentd is back: the "isn't running" card goes by itself.
        const s = shownRef.current;
        if (kind !== "off" && s?.card.kind === "assistant_off" && s.card.safe_mode === null) {
          show(null);
        }
      }),
      on("glass", (d) => setGlassVersion(d.version)),
      on("ask_bar_focus", (d) => {
        setPlaceholder(d.placeholder || DEFAULT_PLACEHOLDER);
        engagedRef.current = true;
        setEngaged(true);
        focusAsk(true);
      }),
      on("a11y", (d) => {
        document.documentElement.classList.toggle("reduce-motion", d.reduce_motion);
        document.documentElement.classList.toggle("high-contrast", d.high_contrast);
      }),
    ];
    call({ call: "surface_ready" }).catch(() => undefined);
    return () => offs.forEach((off) => off());
  }, []);

  // A new answer takes the keyboard when the user is with the dock and not
  // typing something new, so Tab reaches its buttons next.
  useLayoutEffect(() => {
    if (!shown || shown.card.kind === "working") return;
    const a = document.activeElement;
    const idle =
      !a ||
      a === document.body ||
      cardsRef.current?.contains(a) ||
      (a === inputRef.current && inputRef.current.value === "");
    if (idle) headingRef.current?.focus();
  }, [shown?.key]);

  // Room above the dock and clicks for what is shown; the dock alone after.
  const sentLayout = useRef({ px: 0, rects: "" });
  const sync = () => {
    const dock = dockRef.current;
    if (!dock) return;
    const d = dock.getBoundingClientRect();
    let rects: Rect[] = [toRect(d)];
    let px = DOCK_HEIGHT;
    const o = overlayRef.current?.getBoundingClientRect();
    if (engagedRef.current) {
      // Every click, so a click outside can give the keyboard back.
      rects = [{ x: 0, y: 0, width: window.innerWidth, height: window.innerHeight }];
      px = ALL_THE_ROOM;
    } else if (o && o.height > 0) {
      rects.push(toRect(o));
      px = Math.max(px, Math.ceil(window.innerHeight - o.top) + GUTTER);
    }
    const key = JSON.stringify(rects);
    const last = sentLayout.current;
    const grow = px > last.px;
    const height = () => {
      if (px !== last.px) {
        last.px = px;
        void call({ call: "surface_request_height", args: { px } }).catch(() => undefined);
      }
    };
    const clicks = () => {
      if (key !== last.rects) {
        last.rects = key;
        void call({ call: "surface_set_input_rects", args: { rects } }).catch(() => undefined);
      }
    };
    // Growing: room first, then clicks; shrinking: clicks back first.
    if (grow) {
      height();
      clicks();
    } else {
      clicks();
      height();
    }
    // The glass behind the dock is the bottom strip of this screen's
    // wallpaper: line it up with where the dock is.
    const g = glassRef.current;
    if (g) {
      g.style.backgroundSize = `${window.innerWidth}px ${DOCK_HEIGHT}px`;
      g.style.backgroundPosition = `${-d.left}px ${-(d.top - (window.innerHeight - DOCK_HEIGHT))}px`;
    }
  };
  const syncRef = useRef(sync);
  syncRef.current = sync;
  useLayoutEffect(() => syncRef.current());
  useEffect(() => {
    const again = () => syncRef.current();
    window.addEventListener("resize", again);
    const ro = new ResizeObserver(again);
    if (overlayRef.current) ro.observe(overlayRef.current);
    if (dockRef.current) ro.observe(dockRef.current);
    return () => {
      window.removeEventListener("resize", again);
      ro.disconnect();
    };
  }, []);

  // Esc closes the card (an approval card says Not now) and gives the
  // keyboard back to the ask bar; with no card, it gives the keyboard the
  // host gave back.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (shownRef.current) {
        e.preventDefault();
        dismiss();
      } else if (engagedRef.current) {
        e.preventDefault();
        release();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  const noticeTimer = useRef<number | undefined>(undefined);
  const say = (words: string) => {
    window.clearTimeout(noticeTimer.current);
    setNotice(words);
    noticeTimer.current = window.setTimeout(() => setNotice(null), NOTICE_MS);
  };

  const ask = (words: string) => {
    const t = words.trim();
    if (!t) return;
    lastAsk.current = t;
    setText("");
    setPlaceholder(DEFAULT_PLACEHOLDER);
    call({ call: "agent_ask", args: { text: t } }).catch((e: unknown) =>
      show({ kind: "error", message: message(e) }),
    );
  };

  /** A call made from the card now showing: its refusal is said on that card. */
  const fromCard = (p: Promise<unknown>) => {
    const key = shownRef.current?.key;
    p.catch((e: unknown) => {
      if (shownRef.current?.key === key) {
        setNote(message(e));
        setBusyNow(null);
      }
    });
  };

  const decline = (id: string) => {
    if (sent.current.has(id)) return;
    sent.current.add(id);
    void call({ call: "agent_decline", args: { id } }).catch(() => undefined);
  };

  function release() {
    if (!engagedRef.current) return;
    engagedRef.current = false;
    setEngaged(false);
    const a = document.activeElement;
    if (a instanceof HTMLElement) a.blur();
    void call({ call: "surface_release_keyboard" }).catch(() => undefined);
  }

  function dismiss() {
    const s = shownRef.current;
    if (s?.card.kind === "needs_approval" && busyRef.current !== "approve") decline(s.card.id);
    show(null);
    focusAsk(false);
  }

  const approve = (id: string) => {
    if (busyRef.current === "approve") return;
    if (sent.current.has(id)) {
      setNote(ALREADY_ANSWERED);
      return;
    }
    sent.current.add(id);
    setBusyNow("approve");
    fromCard(call({ call: "agent_approve", args: { id } }));
  };

  const notNow = (id: string) => {
    if (busyRef.current === "approve") return;
    decline(id);
    show(null);
    focusAsk(false);
  };

  const undo = (changeId: string) => {
    const k = `undo:${changeId}`;
    if (busyRef.current === "undo") return;
    if (sent.current.has(k)) {
      setNote(ALREADY_UNDONE);
      return;
    }
    sent.current.add(k);
    setBusyNow("undo");
    fromCard(call({ call: "agent_undo", args: { change_id: changeId } }));
  };

  const startAssistant = () => {
    if (busyRef.current === "start") return;
    setBusyNow("start");
    fromCard(call({ call: "agent_start_assistant" }));
  };

  const openApp = (app: DockApp) => {
    let p: Promise<unknown>;
    if (app.windows.length === 0) {
      if (!app.desktop_id) return;
      p = call({ call: "apps_launch", args: { desktop_id: app.desktop_id } });
    } else if (app.active_window !== null) {
      p = call({ call: "windows_act", args: { id: app.active_window, action: "minimise" } });
    } else {
      p = call({ call: "windows_act", args: { id: app.windows[0]!, action: "activate" } });
    }
    p.catch((e: unknown) => say(message(e)));
  };

  const close = () => {
    show(null);
    focusAsk(false);
  };

  const card = shown?.card ?? null;
  const showChips = askFocused && text === "" && !card;
  const glass = glassUrl(glassVersion);
  const apps = [...pinned, ...running];

  return (
    <>
      {engaged && (
        <div
          class="catcher"
          data-part="catcher"
          aria-hidden="true"
          onPointerDown={(e) => {
            e.preventDefault();
            release();
          }}
        />
      )}
      <div class="overlay" ref={overlayRef}>
        {notice && (
          <p class="notice" role="status">
            {notice}
          </p>
        )}
        {showChips && (
          <div class="chips" role="group" aria-label="Suggestions">
            {CHIPS.map((c) => (
              <Chip
                key={c}
                onPick={() => {
                  setText(c);
                  focusAsk(true);
                }}
              >
                {c}
              </Chip>
            ))}
          </div>
        )}
        <div class="cards" ref={cardsRef} aria-live="polite">
          {card && (
            <CardView
              key={shown!.key}
              card={card}
              busy={busy}
              note={note}
              headingRef={headingRef}
              canRetry={lastAsk.current !== null}
              on={{
                approve,
                notNow,
                undo,
                close,
                start: startAssistant,
                retry: () => ask(lastAsk.current ?? ""),
                settings: () =>
                  fromCard(call({ call: "shell_open", args: { target: "control_centre" } })),
              }}
            />
          )}
        </div>
      </div>
      <nav class="dock" ref={dockRef} aria-label="Dock">
        <div
          class="glass"
          ref={glassRef}
          aria-hidden="true"
          style={glass ? { backgroundImage: `url(${glass})` } : undefined}
        />
        <form
          class="ask"
          onSubmit={(e) => {
            e.preventDefault();
            ask(text);
          }}
        >
          <span class="spark" aria-hidden="true">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M12 3l2.2 5.3L20 10.5l-5.8 2.2L12 18l-2.2-5.3L4 10.5l5.8-2.2z" />
            </svg>
          </span>
          <label class="sr-only" for="ask">
            Ask the computer
          </label>
          <input
            id="ask"
            ref={inputRef}
            type="text"
            autocomplete="off"
            spellcheck={false}
            placeholder={placeholder}
            value={text}
            onInput={(e) => setText(e.currentTarget.value)}
            onFocus={() => setAskFocused(!quietFocus.current)}
            onBlur={() => {
              setAskFocused(false);
              if (text === "") setPlaceholder(DEFAULT_PLACEHOLDER);
            }}
          />
          <button type="button" class="mic" aria-label="Speak instead" onClick={() => say("Voice is coming soon")}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
              <rect x="9" y="3" width="6" height="12" rx="3" />
              <path d="M5 11a7 7 0 0 0 14 0M12 18v3" />
            </svg>
          </button>
        </form>
        {apps.length > 0 && <span class="sep" aria-hidden="true" />}
        <ul class="apps" aria-label="Apps">
          {apps.map((app, i) => {
            const t = tile(app.name);
            const open = app.windows.length > 0;
            return (
              <li key={`${app.desktop_id ?? ""}:${i}`}>
                <button
                  type="button"
                  class="app"
                  data-part="app"
                  data-running={open ? "true" : "false"}
                  data-active={app.active_window !== null ? "true" : "false"}
                  aria-label={open ? `${app.name}, open` : app.name}
                  title={app.detail ?? app.name}
                  onClick={() => openApp(app)}
                >
                  <span class={`tile ${t.tone}`} aria-hidden="true">
                    {t.letter}
                  </span>
                  {open && <span class="dot" aria-hidden="true" />}
                </button>
              </li>
            );
          })}
        </ul>
      </nav>
    </>
  );
}

type Handlers = {
  approve(id: string): void;
  notNow(id: string): void;
  undo(changeId: string): void;
  close(): void;
  start(): void;
  retry(): void;
  settings(): void;
};

function CardView({
  card,
  busy,
  note,
  headingRef,
  canRetry,
  on,
}: {
  card: AgentCard;
  busy: Busy;
  note: string | null;
  headingRef: Ref<HTMLHeadingElement>;
  canRetry: boolean;
  on: Handlers;
}) {
  const closeBtn = (
    <Button onClick={on.close} data-part="close">
      Close
    </Button>
  );
  const noteLine = note && (
    <p class="card-note" role="alert">
      {note}
    </p>
  );
  switch (card.kind) {
    case "working": {
      const heading =
        card.place === "device"
          ? "Working on this device…"
          : card.place === "cloud"
            ? "Working in the cloud…"
            : "Thinking…";
      return (
        <Card kind="working" heading={heading} headingRef={headingRef}>
          <span class={`pulse ${card.place ?? "thinking"}`} aria-hidden="true" />
        </Card>
      );
    }
    case "done":
      return (
        <Card
          kind="done"
          place={card.place}
          heading={card.message}
          headingRef={headingRef}
          actions={
            <>
              {card.change_id !== null && (
                <Button busy={busy === "undo"} onClick={() => on.undo(card.change_id!)}>
                  Undo
                </Button>
              )}
              {closeBtn}
            </>
          }
        >
          {noteLine}
        </Card>
      );
    case "needs_approval": {
      const answering = busy === "approve";
      return (
        <Card
          kind="needs_approval"
          place={card.place}
          heading={card.summary}
          headingRef={headingRef}
          actions={
            <>
              <Button primary busy={answering} onClick={() => on.approve(card.id)}>
                {card.approve_label}
              </Button>
              <Button busy={answering} onClick={() => on.notNow(card.id)}>
                Not now
              </Button>
            </>
          }
        >
          <ul class="details" data-part="details">
            {card.details.map((d, i) => (
              <li key={i} dir="auto">
                {d}
              </li>
            ))}
          </ul>
          {card.not_run.length > 0 && (
            <div class="not-run" data-part="not-run">
              <p class="label">Not run yet</p>
              <ul>
                {card.not_run.map((d, i) => (
                  <li key={i} dir="auto">
                    {d}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {noteLine}
        </Card>
      );
    }
    case "refused":
      return (
        <Card kind="refused" heading={card.message} headingRef={headingRef} actions={closeBtn}>
          {noteLine}
        </Card>
      );
    case "error":
      return (
        <Card
          kind="error"
          heading={card.message}
          headingRef={headingRef}
          actions={
            <>
              {canRetry && <Button onClick={on.retry}>Try again</Button>}
              {closeBtn}
            </>
          }
        >
          {noteLine}
        </Card>
      );
    case "assistant_off":
      return card.safe_mode === null ? (
        <Card
          kind="assistant_off"
          heading="Pikko's assistant isn't running"
          headingRef={headingRef}
          actions={
            <>
              <Button primary busy={busy === "start"} onClick={on.start}>
                {busy === "start" ? "Starting…" : "Start it"}
              </Button>
              {closeBtn}
            </>
          }
        >
          <p class="card-body">Asks wait until it's back. Your apps and files are fine.</p>
          {noteLine}
        </Card>
      ) : (
        <Card
          kind="safe_mode"
          heading={card.safe_mode}
          headingRef={headingRef}
          actions={
            <>
              <Button primary onClick={on.settings}>
                Check my settings
              </Button>
              {closeBtn}
            </>
          }
        >
          {noteLine}
        </Card>
      );
    case "assistant_too_old":
      return (
        <Card kind="assistant_too_old" heading="Pikko's assistant needs an update." headingRef={headingRef} actions={closeBtn}>
          {noteLine}
        </Card>
      );
  }
}

const root = document.getElementById("root");
if (root) {
  render(<Dock />, root);
}
