// The dock, on the main screen: the ask bar (with suggestion chips while it
// is empty), the microphone, pinned apps, running apps and All apps (which
// opens the command bar), and above it the
// assistant's card: Working, Done (with Undo), Needs your OK (agentd's exact
// lists, its approve label and Not now), Refused, an error (Try again), or
// the assistant being off (Start it) or in safe mode (Check my settings).
//
// The host sends the dock's state (`dock`, `indicator`, `glass`) once this
// page is ready. The answer to the user's ask comes as `agent_card`; the
// answer to an approve or an undo comes back as that call's reply, in the
// place of the card clicked; agentd's own cards (pushed approvals, safe
// mode) come as `agent_card_pushed`, and approvals asked for in the command
// bar's AI chat as `agent_card_queued`; both wait in a queue behind the
// user's answer. No card is ever dropped or replaced unseen. Every name, title and word from agentd
// is outside text: text nodes only.
//
// Asks-first stays asks-first: one approve per click (a double-click or a
// second Enter sends nothing more; the host checks again), no "always
// allow", and Esc on an approval card is Not now. A card's buttons take a
// click only once the card has been up a moment (they look unavailable
// until then) and only when the press started on that same card, so a
// click meant for the card before never lands on the one that replaced it.
//
// The surface reserves the dock's height at the bottom of the screen. While
// a card, the chips or a notice is shown it asks the host for room above
// the dock and takes clicks only on the dock and on what is shown.
//
// A Super tap (or the menu bar's "Ask to change") has the host give the
// dock the keyboard outright (`ask_bar_focus`). Until it is given back
// (`surface_release_keyboard`: Esc, a click anywhere outside the dock and
// its card, opening an app; or the host takes it back itself:
// `keyboard_released`), the surface covers the screen with a clear layer
// that takes that click: windows can't take the keyboard while the dock
// holds it, and the host can't see clicks on them. Super+D
// (`keyboard_focus`) holds the keyboard the same way, on the first app.
import { render, type ComponentChildren, type RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "./dock.css";
import { call, on } from "../../lib/bridge";
import type { AgentCard } from "../../gen/AgentCard";
import type { DockApp } from "../../gen/DockApp";
import type { Rect } from "../../gen/Rect";
import type { Where } from "../../gen/Where";
import { Button } from "../../lib/components/Button";
import { Card } from "../../lib/components/Card";
import { Chip } from "../../lib/components/Chip";
import { cannedText } from "./canned";

/** What the dock reserves (pikko_shell_core::dock::DOCK_HEIGHT). */
const DOCK_HEIGHT = 96;
/** The most room asked for while holding the keyboard (the host limits
 * it to the screen, below the menu bar). */
const ALL_THE_ROOM = 4096;
/** Room for the shadow above what is shown. */
const GUTTER = 16;
const NOTICE_MS = 4000;
/** How long a new card is up before its buttons take a click. */
const ARM_MS = 600;
/** How long "Starting…" waits for the assistant. */
const START_MS = 15000;
const DEFAULT_PLACEHOLDER = "Ask your computer anything";
const CHIPS = ["Make the text bigger", "Free up space", "Pause the music"];
const ALREADY_ANSWERED = "You already answered this.";
const ALREADY_UNDONE = "That's already being put back.";
const NOT_STARTED = "Pikko's assistant didn't start. Try again in a moment.";
/** What a card agentd raised by itself says, in the shell's own words. */
const PUSHED_ASKER = "Pikko is asking on its own";
/** What a card asked for in the command bar's AI chat says. */
const CHAT_ASKER = "You asked in AI chat";

type Busy = "approve" | "undo" | "start" | null;
/** Where a card came from: the user's ask, an approve's or undo's answer,
 * agentd by itself, or an ask in AI chat. Only an ask's error offers Try
 * again. */
type Origin = "ask" | "answer" | "push" | "chat";
/** `asker`: the shell's words for who raised it when the user didn't ask
 * here (kept by the card that answers it). */
type Shown = { card: AgentCard; key: number; origin: Origin; asker: string | undefined };

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** A reply's `ok` as a card, if it is one. */
function asCard(v: unknown): AgentCard | null {
  return v !== null && typeof v === "object" && typeof (v as { kind?: unknown }).kind === "string"
    ? (v as AgentCard)
    : null;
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

const isStartCard = (c: AgentCard) => c.kind === "assistant_off" && c.safe_mode === null;

function Dock() {
  const [pinned, setPinned] = useState<DockApp[]>([]);
  const [running, setRunning] = useState<DockApp[]>([]);
  /** The answer to the user's ask (or to a card they answered), in front. */
  const [own, setOwn] = useState<Shown | null>(null);
  /** agentd's own cards, waiting behind it, oldest first. */
  const [queue, setQueue] = useState<Shown[]>([]);
  const [busy, setBusy] = useState<{ key: number; what: Busy } | null>(null);
  const [note, setNote] = useState<{ key: number; text: string } | null>(null);
  const [armed, setArmed] = useState<number | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [placeholder, setPlaceholder] = useState(DEFAULT_PLACEHOLDER);
  const [text, setText] = useState("");
  const [askFocused, setAskFocused] = useState(false);
  const [glassVersion, setGlassVersion] = useState(0);
  /** The tour's chip (first-run, R18), while the tour is on. */
  const [tour, setTour] = useState<string | null>(null);
  const tourRef = useRef<string | null>(null);
  /** The host gave the dock the keyboard; it must be given back. */
  const [engaged, setEngaged] = useState(false);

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
  const engagedRef = useRef(false);
  engagedRef.current = engaged;
  const ownRef = useRef<Shown | null>(null);
  ownRef.current = own;
  const queueRef = useRef<Shown[]>([]);
  queueRef.current = queue;
  const shown = own ?? queue[0] ?? null;
  const shownRef = useRef<Shown | null>(null);
  shownRef.current = shown;
  /** As of now, before the next render (a double-click's second click
   * comes before it): what is busy, which card is armed, and which card
   * the last press started on. */
  const busyRef = useRef<{ key: number; what: Busy } | null>(null);
  const armedRef = useRef<number | null>(null);
  const downRef = useRef<number | null>(null);
  /** The next focus of the ask bar is the keyboard coming back (after a
   * card), not the user going there: no chips for it. */
  const quietFocus = useRef(false);

  const setBusyNow = (b: { key: number; what: Busy } | null) => {
    busyRef.current = b;
    setBusy(b);
  };

  const focusAsk = (chips: boolean) => {
    quietFocus.current = !chips;
    inputRef.current?.focus();
    quietFocus.current = false;
  };

  /** The tour is over (a reply came, or the chip was dismissed): the chip
   * goes and the host is told once. */
  const endTour = () => {
    if (tourRef.current === null) return;
    tourRef.current = null;
    setTour(null);
    call({ call: "first_run_tour_done" }).catch(() => undefined);
  };

  const askerOf = (origin: Origin) =>
    origin === "push" ? PUSHED_ASKER : origin === "chat" ? CHAT_ASKER : undefined;
  const make = (card: AgentCard, origin: Origin, asker = askerOf(origin)): Shown => ({
    card,
    key: ++keyRef.current,
    origin,
    asker,
  });

  /** The card with `key` becomes `card` (an approve's or undo's answer); if
   * that card is gone, the answer still shows (in front, or queued). */
  const replace = (key: number, card: AgentCard) => {
    const was = ownRef.current?.key === key ? ownRef.current : queueRef.current.find((s) => s.key === key);
    const next = make(card, "answer", was?.asker);
    if (ownRef.current?.key === key) {
      setOwn(next);
    } else if (queueRef.current.some((s) => s.key === key)) {
      setQueue((q) => q.map((s) => (s.key === key ? next : s)));
    } else if (!ownRef.current) {
      setOwn(next);
    } else {
      setQueue((q) => [...q, next]);
    }
  };

  /** The card with `key` goes (closed, answered Not now). */
  const remove = (key: number) => {
    if (ownRef.current?.key === key) setOwn(null);
    setQueue((q) => q.filter((s) => s.key !== key));
  };

  useEffect(() => {
    const offs = [
      on("dock", (d) => {
        setPinned(d.pinned);
        setRunning(d.running);
      }),
      on("agent_card", (c) => {
        setOwn(make(c, "ask"));
        endTour();
      }),
      // The host's chip (or its removal): never echoed back as tour_done.
      on("tour_hint", (d) => {
        tourRef.current = d.chip;
        setTour(d.chip);
      }),
      on("agent_card_pushed", (c) => setQueue((q) => [...q, make(c, "push")])),
      on("agent_card_queued", (c) => setQueue((q) => [...q, make(c, "chat")])),
      on("indicator", (d) => {
        // agentd is back: the "isn't running" cards go by themselves.
        if (d.state.kind === "off") return;
        if (ownRef.current && isStartCard(ownRef.current.card)) setOwn(null);
        setQueue((q) => q.filter((s) => !isStartCard(s.card)));
      }),
      on("glass", (d) => setGlassVersion(d.version)),
      on("ask_bar_focus", (d) => {
        setPlaceholder(d.placeholder || DEFAULT_PLACEHOLDER);
        engagedRef.current = true;
        setEngaged(true);
        focusAsk(true);
      }),
      // Super+D: the keyboard on the dock's first app (All apps when
      // there are none), held the same way until it is given back.
      on("keyboard_focus", () => {
        engagedRef.current = true;
        setEngaged(true);
        const first = dockRef.current?.querySelector<HTMLButtonElement>('[data-part="app"], .all-apps');
        first?.focus();
      }),
      on("keyboard_released", () => letGo()),
      // Settings' canned ask, relayed by the shell: its fixed words go in
      // the ask bar as if typed, then the same path as a typed ask.
      on("dock_canned_ask", (d) => {
        const words = cannedText(d.kind);
        if (words === null) return;
        askRef.current(words);
      }),
    ];
    call({ call: "surface_ready" }).catch(() => undefined);
    return () => offs.forEach((off) => off());
  }, []);

  // A new card: its buttons wait a moment, and nothing busy or said
  // carries over from the card before.
  useLayoutEffect(() => {
    armedRef.current = null;
    setArmed(null);
    downRef.current = null;
    if (busyRef.current && busyRef.current.key !== shown?.key) setBusyNow(null);
    if (!shown) return;
    const key = shown.key;
    const t = window.setTimeout(() => {
      armedRef.current = key;
      setArmed(key);
    }, ARM_MS);
    return () => window.clearTimeout(t);
  }, [shown?.key]);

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

  // Esc closes the card (an approval card says Not now) and gives back the
  // keyboard the host gave.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      const handled = shownRef.current !== null || engagedRef.current;
      if (shownRef.current) dismiss();
      if (engagedRef.current) release();
      if (handled) e.preventDefault();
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
      setOwn(make({ kind: "error", message: message(e) }, "ask")),
    );
  };

  const askRef = useRef(ask);
  askRef.current = ask;

  /** The page stops holding the keyboard (the host has it back). */
  function letGo() {
    if (!engagedRef.current) return;
    engagedRef.current = false;
    setEngaged(false);
    const a = document.activeElement;
    if (a instanceof HTMLElement) a.blur();
  }

  /** Gives the keyboard the host gave back. */
  function release() {
    if (!engagedRef.current) return;
    letGo();
    void call({ call: "surface_release_keyboard" }).catch(() => undefined);
  }

  const decline = (id: string) => {
    if (sent.current.has(id)) return;
    sent.current.add(id);
    void call({ call: "agent_decline", args: { id } }).catch(() => undefined);
  };

  function dismiss() {
    const s = shownRef.current;
    if (!s) return;
    const answering = busyRef.current?.key === s.key && busyRef.current.what === "approve";
    if (s.card.kind === "needs_approval" && !answering) decline(s.card.id);
    remove(s.key);
    focusAsk(false);
  }

  /** A call from card `key`: its answer takes the card's place; a refusal
   * is said on that card in words. */
  const fromCard = (key: number, p: Promise<unknown>, answers: boolean) => {
    p.then(
      (ok) => {
        const card = answers ? asCard(ok) : null;
        if (card) replace(key, card);
      },
      (e: unknown) => {
        if (shownRef.current?.key === key) {
          setNote({ key, text: message(e) });
          setBusyNow(null);
        }
      },
    );
  };

  const isBusy = (key: number) => busyRef.current?.key === key && busyRef.current.what !== null;

  const approve = (key: number, id: string) => {
    if (isBusy(key)) return;
    if (sent.current.has(id)) {
      setNote({ key, text: ALREADY_ANSWERED });
      return;
    }
    sent.current.add(id);
    setBusyNow({ key, what: "approve" });
    fromCard(key, call({ call: "agent_approve", args: { id } }), true);
  };

  const notNow = (key: number, id: string) => {
    if (isBusy(key)) return;
    decline(id);
    remove(key);
    focusAsk(false);
  };

  const undo = (key: number, changeId: string) => {
    if (isBusy(key)) return;
    const k = `undo:${changeId}`;
    if (sent.current.has(k)) {
      setNote({ key, text: ALREADY_UNDONE });
      return;
    }
    sent.current.add(k);
    setBusyNow({ key, what: "undo" });
    fromCard(key, call({ call: "agent_undo", args: { change_id: changeId } }), true);
  };

  const startTimer = useRef<number | undefined>(undefined);
  const startAssistant = (key: number) => {
    if (isBusy(key)) return;
    setBusyNow({ key, what: "start" });
    fromCard(key, call({ call: "agent_start_assistant" }), false);
    // Not back in a while: say so, and offer Start it again.
    window.clearTimeout(startTimer.current);
    startTimer.current = window.setTimeout(() => {
      if (busyRef.current?.key === key && busyRef.current.what === "start") {
        setBusyNow(null);
        setNote({ key, text: NOT_STARTED });
      }
    }, START_MS);
  };

  /** All apps: the Apps grid opens (and takes the keyboard). */
  const openAppsGrid = () => {
    release();
    call({ call: "shell_open", args: { target: "apps_grid" } }).catch((e: unknown) => say(message(e)));
  };

  /** Overview: the spaces and "Go back in time" open (and take the keyboard). */
  const openOverview = () => {
    release();
    call({ call: "shell_open", args: { target: "overview" } }).catch((e: unknown) => say(message(e)));
  };

  const openApp = (app: DockApp) => {
    // The app gets the keyboard, not the dock.
    release();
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

  const close = (key: number) => {
    remove(key);
    focusAsk(false);
  };

  /** A button's action on card `key`: only once the card is armed, and for
   * a pointer click only when the press started on this card. */
  const act = (key: number, fn: () => void) => (e: MouseEvent) => {
    if (armedRef.current !== key) return;
    if (e.detail > 0 && downRef.current !== key) return;
    fn();
  };

  const waiting = queue.length - (own ? 0 : 1);
  const showChips = askFocused && text === "" && !shown;
  const showTour = tour !== null && !shown && !showChips;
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
        {showTour && (
          <div class="tour" role="group" aria-label="Tour" data-part="tour">
            <div class="tour-row">
              <Chip
                onPick={() => {
                  // "Try: make the text bigger" asks "Make the text bigger".
                  const words = (tour ?? "").replace(/^Try:\s*/, "");
                  const ask_ = words.charAt(0).toLocaleUpperCase() + words.slice(1);
                  setText(ask_);
                  ask(ask_);
                }}
              >
                {tour}
              </Chip>
              <button type="button" class="tour-x" data-part="tour-dismiss" aria-label="Dismiss the tip" onClick={endTour}>
                ×
              </button>
            </div>
            <span class="tour-pointer" aria-hidden="true" />
          </div>
        )}
        {shown && waiting > 0 && (
          <p class="queue-cue" data-part="queue-cue">
            {waiting === 1 ? "1 more card waiting" : `${waiting} more cards waiting`}
          </p>
        )}
        <div class="cards" ref={cardsRef} aria-live="polite">
          {shown && (
            <CardView
              key={shown.key}
              card={shown.card}
              cardKey={shown.key}
              armed={armed === shown.key}
              busy={busy?.key === shown.key ? busy.what : null}
              note={note?.key === shown.key ? note.text : null}
              headingRef={headingRef}
              canRetry={shown.origin === "ask" && lastAsk.current !== null}
              asker={shown.asker}
              onDown={() => {
                downRef.current = shown.key;
              }}
              act={act}
              on={{
                approve,
                notNow,
                undo,
                close,
                start: startAssistant,
                retry: () => ask(lastAsk.current ?? ""),
                settings: (key) =>
                  fromCard(key, call({ call: "shell_open", args: { target: "control_centre" } }), false),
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
        <span class="sep" aria-hidden="true" />
        <button type="button" class="app overview-btn" aria-label="Overview" title="Overview" onClick={openOverview}>
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="4" width="8" height="7" rx="1.5" />
            <rect x="13" y="4" width="8" height="7" rx="1.5" />
            <rect x="3" y="14" width="8" height="6" rx="1.5" />
            <rect x="13" y="14" width="8" height="6" rx="1.5" />
          </svg>
        </button>
        <button type="button" class="app all-apps" aria-label="All apps" title="All apps" onClick={openAppsGrid}>
          <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <circle cx="6" cy="6" r="2" />
            <circle cx="12" cy="6" r="2" />
            <circle cx="18" cy="6" r="2" />
            <circle cx="6" cy="12" r="2" />
            <circle cx="12" cy="12" r="2" />
            <circle cx="18" cy="12" r="2" />
            <circle cx="6" cy="18" r="2" />
            <circle cx="12" cy="18" r="2" />
            <circle cx="18" cy="18" r="2" />
          </svg>
        </button>
      </nav>
    </>
  );
}

type Handlers = {
  approve(key: number, id: string): void;
  notNow(key: number, id: string): void;
  undo(key: number, changeId: string): void;
  close(key: number): void;
  start(key: number): void;
  retry(): void;
  settings(key: number): void;
};

type CardProps = {
  card: AgentCard;
  cardKey: number;
  armed: boolean;
  busy: Busy;
  note: string | null;
  headingRef: RefObject<HTMLHeadingElement | null>;
  canRetry: boolean;
  asker?: string;
  onDown(): void;
  act(key: number, fn: () => void): (e: MouseEvent) => void;
  on: Handlers;
};

function CardView({ card, cardKey, armed, busy, note, headingRef, canRetry, asker, onDown, act, on }: CardProps) {
  const k = cardKey;
  /** A card button: unavailable (and dimmed) until the card is armed. */
  const btn = (label: string, fn: () => void, opts: { primary?: boolean; working?: boolean } = {}) => (
    <Button
      primary={opts.primary}
      busy={!armed || opts.working}
      class={armed ? undefined : "arming"}
      onClick={act(k, fn)}
    >
      {label}
    </Button>
  );
  const closeBtn = btn("Close", () => on.close(k));
  const noteLine = note && (
    <p class="card-note" role="alert">
      {note}
    </p>
  );
  const frame = (
    kind: string,
    heading: string,
    body: ComponentChildren,
    actions?: ComponentChildren,
    place?: Where | null,
  ) => (
    <Card
      kind={kind}
      place={place}
      heading={heading}
      headingRef={headingRef}
      actions={actions}
      armed={armed}
      onDown={onDown}
      asker={asker}
      clamp={kind === "needs_approval"}
    >
      {body}
    </Card>
  );
  switch (card.kind) {
    case "working": {
      const heading =
        card.place === "device"
          ? "Working on this device…"
          : card.place === "cloud"
            ? "Working in the cloud…"
            : "Thinking…";
      return frame("working", heading, <span class={`pulse ${card.place ?? "thinking"}`} aria-hidden="true" />);
    }
    case "done":
      return frame(
        "done",
        card.message,
        noteLine,
        <>
          {card.change_id !== null && btn("Undo", () => on.undo(k, card.change_id!), { working: busy === "undo" })}
          {closeBtn}
        </>,
        card.place,
      );
    case "needs_approval": {
      const answering = busy === "approve";
      return frame(
        "needs_approval",
        card.summary,
        <>
          <Details items={card.details} />
          {card.not_run.length > 0 && (
            <div class="not-run" data-part="not-run">
              <p class="label">Not run yet</p>
              <ul tabIndex={0} aria-label="Not run yet">
                {card.not_run.map((d, i) => (
                  <li key={i} dir="auto">
                    {d}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {noteLine}
        </>,
        <>
          {btn(card.approve_label, () => on.approve(k, card.id), { primary: true, working: answering })}
          {btn("Not now", () => on.notNow(k, card.id), { working: answering })}
        </>,
        card.place,
      );
    }
    case "refused":
      return frame("refused", card.message, noteLine, closeBtn);
    case "error":
      return frame(
        "error",
        card.message,
        noteLine,
        <>
          {canRetry && btn("Try again", on.retry)}
          {closeBtn}
        </>,
      );
    case "assistant_off":
      return card.safe_mode === null
        ? frame(
            "assistant_off",
            "Pikko's assistant isn't running",
            <>
              <p class="card-body">Asks wait until it's back. Your apps and files are fine.</p>
              {noteLine}
            </>,
            <>
              {btn(busy === "start" ? "Starting…" : "Start it", () => on.start(k), {
                primary: true,
                working: busy === "start",
              })}
              {closeBtn}
            </>,
          )
        : frame(
            "safe_mode",
            card.safe_mode,
            noteLine,
            <>
              {btn("Check my settings", () => on.settings(k), { primary: true })}
              {closeBtn}
            </>,
          );
    case "assistant_too_old":
      return frame("assistant_too_old", "Pikko's assistant needs an update.", noteLine, closeBtn);
  }
}

/** An approval's exact list: always its first items in view, scrollable
 * from the keyboard, and saying how many more are below. */
function Details({ items }: { items: string[] }) {
  const ref = useRef<HTMLUListElement>(null);
  const [more, setMore] = useState(0);
  useLayoutEffect(() => {
    const ul = ref.current;
    if (!ul) return;
    const count = () => {
      const bottom = ul.getBoundingClientRect().bottom;
      let below = 0;
      for (const li of Array.from(ul.children)) {
        if (li.getBoundingClientRect().bottom > bottom + 1) below++;
      }
      setMore(below);
    };
    count();
    ul.addEventListener("scroll", count);
    const ro = new ResizeObserver(count);
    ro.observe(ul);
    return () => {
      ul.removeEventListener("scroll", count);
      ro.disconnect();
    };
  }, [items]);
  return (
    <>
      <ul
        class={more > 0 ? "details more" : "details"}
        data-part="details"
        ref={ref}
        tabIndex={0}
        aria-label="What changes"
        style={{ minHeight: `${Math.min(items.length, 3) * 40}px` }}
      >
        {items.map((d, i) => (
          <li key={i} dir="auto">
            {d}
          </li>
        ))}
      </ul>
      {more > 0 && (
        <p class="more-cue" data-part="more" aria-hidden="true">
          {`${more} more — scroll`}
        </p>
      )}
    </>
  );
}

const root = document.getElementById("root");
if (root) {
  render(<Dock />, root);
}
