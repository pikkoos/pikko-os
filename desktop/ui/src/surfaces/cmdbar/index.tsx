// The command bar (board: Launcher), opened by Super+Space or the dock's All
// apps: a search field, the modes (All works here; Clipboard, Snippets,
// Windows and AI chat come in a later update), the results in groups (at
// most eight each), a detail pane for the selected one, and its Actions menu
// (Open, Open with, Copy path, Pin to dock).
//
// Keys: the field keeps the keyboard. Up and Down move the selection (it
// wraps), Enter opens the selected result, Ctrl+K opens its Actions menu
// (arrows, Enter; Esc closes the menu and gives focus back to the field),
// Esc anywhere else closes the bar. A click outside the bar closes it too.
// The page tells the host when the menu opens and closes (`surface_menu`):
// the host closes the bar on Esc itself unless the menu is open, and even
// then if the page doesn't answer, so a hung page never keeps the keyboard.
//
// What is typed goes to the host only (`search_query`), never to the
// assistant; the host answers with `results`. query_id 0 comes when the bar
// closes: the field empties so it opens empty; nothing typed after it opens
// is cleared. Results are opened only by the tokens in the latest results.
// Names, folders and answers are outside text: text nodes only.
import { render } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "./cmdbar.css";
import { call, on } from "../../lib/bridge";
import type { ResultAction } from "../../gen/ResultAction";
import type { ResultGroup } from "../../gen/ResultGroup";
import type { ResultItem } from "../../gen/ResultItem";
import type { ResultKind } from "../../gen/ResultKind";
import type { SearchMode } from "../../gen/SearchMode";
import { Menu, type MenuItem } from "../../lib/components/Menu";

/** How long typing rests before the host is asked. */
const QUERY_MS = 60;
const PLACEHOLDER = "Search apps, files, settings and commands";
const PINNED = "Pinned to the dock.";

const GROUP_TITLES: Record<ResultKind, string> = {
  apps: "Apps",
  files: "Files",
  settings: "Settings",
  commands: "Commands",
  calculator: "Calculator",
};
/** What Enter (and the menu's first entry) does, by kind. */
const OPEN_LABELS: Record<ResultKind, string> = {
  apps: "Open",
  files: "Open",
  settings: "Open",
  commands: "Run",
  calculator: "Copy answer",
};
/** What the detail pane calls a result, by kind. */
const KIND_LABELS: Record<ResultKind, string> = {
  apps: "App",
  files: "File",
  settings: "Setting",
  commands: "Command",
  calculator: "Answer",
};
const MODES: { mode: SearchMode; label: string }[] = [
  { mode: "all", label: "All" },
  { mode: "clipboard", label: "Clipboard" },
  { mode: "snippets", label: "Snippets" },
  { mode: "windows", label: "Windows" },
  { mode: "ai_chat", label: "AI chat" },
];
const TILES = ["sky", "coral", "peach", "mist"] as const;

type Row = { item: ResultItem; kind: ResultKind };

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** A result's tile: its first character on a colour from its name. */
function tile(name: string): { letter: string; tone: (typeof TILES)[number] } {
  const first = new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(name)[Symbol.iterator]().next();
  const letter = first.done ? "?" : first.value.segment.toLocaleUpperCase();
  let h = 0;
  for (const c of name) h = (h * 31 + (c.codePointAt(0) ?? 0)) >>> 0;
  return { letter, tone: TILES[h % TILES.length]! };
}

function Tile({ row, big }: { row: Row; big?: boolean }) {
  const t = tile(row.item.title);
  const glyph = row.kind === "calculator" ? "=" : row.kind === "commands" ? "›" : t.letter;
  return (
    <span class={`tile ${row.kind === "apps" ? t.tone : "plain"}${big ? " big" : ""}`} aria-hidden="true">
      {glyph}
    </span>
  );
}

function CommandBar() {
  const [text, setText] = useState("");
  const [groups, setGroups] = useState<ResultGroup[]>([]);
  const [sel, setSel] = useState(0);
  const [menuOpen, setMenuOpen] = useState(false);
  const [notice, setNotice] = useState("");
  const fieldRef = useRef<HTMLInputElement>(null);
  const actionsRef = useRef<HTMLButtonElement>(null);
  const lastId = useRef(0);
  const timer = useRef<number | undefined>(undefined);

  const rows: Row[] = groups.flatMap((g) => g.items.map((item) => ({ item, kind: g.kind })));
  const current: Row | undefined = rows[Math.min(sel, rows.length - 1)];

  const focusField = () => fieldRef.current?.focus();
  const close = () => void call({ call: "surface_close" }).catch(() => undefined);

  useEffect(() => {
    const offs = [
      on("results", (d) => {
        if (d.query_id === 0) {
          // Closed: start empty next time.
          window.clearTimeout(timer.current);
          setText("");
          setNotice("");
          setMenuOpen(false);
          lastId.current = 0;
          focusField();
        } else if (d.query_id < lastId.current) {
          return;
        } else {
          lastId.current = d.query_id;
        }
        setGroups(d.groups);
        setSel(0);
      }),
      on("a11y", (d) => {
        document.documentElement.classList.toggle("reduce-motion", d.reduce_motion);
        document.documentElement.classList.toggle("high-contrast", d.high_contrast);
      }),
    ];
    focusField();
    call({ call: "surface_ready" }).catch(() => undefined);
    return () => offs.forEach((off) => off());
  }, []);

  // Ctrl+K opens (or closes) the selected result's Actions menu, and Esc
  // closes the menu if it is open, else the bar, wherever focus is (the
  // menu's own Esc stops there). Listened to once; it reads what is shown
  // now through refs, so a key pressed right after new results arrive is
  // never lost.
  const shownRef = useRef<{ current: Row | undefined; menuOpen: boolean }>({ current: undefined, menuOpen: false });
  shownRef.current = { current, menuOpen };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (shownRef.current.menuOpen) {
          setMenuOpen(false);
          focusField();
        } else {
          close();
        }
        return;
      }
      if (e.ctrlKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (shownRef.current.menuOpen) {
          setMenuOpen(false);
          focusField();
        } else if (shownRef.current.current) {
          setMenuOpen(true);
        }
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  // The host lets Esc through to the page only while the menu is open.
  const toldMenu = useRef(false);
  useEffect(() => {
    if (toldMenu.current === menuOpen) return;
    toldMenu.current = menuOpen;
    call({ call: "surface_menu", args: { open: menuOpen } }).catch(() => undefined);
  }, [menuOpen]);

  const query = (value: string) => {
    setText(value);
    setNotice("");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      call({ call: "search_query", args: { text: value, mode: "all" } }).catch(() => undefined);
    }, QUERY_MS);
  };

  const open = (row: Row | undefined) => {
    if (!row) return;
    setNotice("");
    call({ call: "search_open", args: { token: row.item.token } }).catch((e: unknown) => setNotice(message(e)));
  };

  const act = (row: Row, action: ResultAction) => {
    setMenuOpen(false);
    setNotice("");
    focusField();
    call({ call: "search_action", args: { token: row.item.token, action } })
      .then(() => {
        if (action.kind === "pin_to_dock") setNotice(PINNED);
      })
      .catch((e: unknown) => setNotice(message(e)));
  };

  const onFieldKey = (e: KeyboardEvent) => {
    const n = rows.length;
    switch (e.key) {
      case "ArrowDown":
        if (n > 0) setSel((s) => (Math.min(s, n - 1) + 1) % n);
        break;
      case "ArrowUp":
        if (n > 0) setSel((s) => (Math.min(s, n - 1) - 1 + n) % n);
        break;
      case "Enter":
        open(current);
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  const menuItems = (row: Row): MenuItem[] => {
    const items: MenuItem[] = [{ label: OPEN_LABELS[row.kind], onSelect: () => act(row, { kind: "open" }) }];
    for (const app of row.item.open_with) {
      items.push({
        label: `Open with ${app.name}`,
        onSelect: () => act(row, { kind: "open_with", desktop_id: app.desktop_id }),
      });
    }
    if (row.item.copyable) items.push({ label: "Copy path", onSelect: () => act(row, { kind: "copy_path" }) });
    if (row.item.pinnable) items.push({ label: "Pin to dock", onSelect: () => act(row, { kind: "pin_to_dock" }) });
    return items;
  };

  const optionId = (i: number) => `result-${i}`;
  let index = -1;

  return (
    <>
      <div
        class="catcher"
        aria-hidden="true"
        onPointerDown={(e) => {
          if (e.target === e.currentTarget) close();
        }}
      />
      <div class="bar" role="dialog" aria-label="Command bar">
        <div class="search">
          <svg class="glass" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <circle cx="11" cy="11" r="7" />
            <path d="M20 20l-3.5-3.5" />
          </svg>
          <input
            id="q"
            ref={fieldRef}
            type="text"
            role="combobox"
            aria-label="Search"
            aria-autocomplete="list"
            aria-expanded={rows.length > 0 ? "true" : "false"}
            aria-controls="results"
            aria-activedescendant={current ? optionId(rows.indexOf(current)) : undefined}
            autocomplete="off"
            spellcheck={false}
            placeholder={PLACEHOLDER}
            value={text}
            onInput={(e) => query(e.currentTarget.value)}
            onKeyDown={onFieldKey}
          />
        </div>
        <div class="modes" role="group" aria-label="Modes">
          {MODES.map((m) => (
            <button
              key={m.mode}
              type="button"
              class="mode"
              aria-pressed={m.mode === "all" ? "true" : "false"}
              disabled={m.mode !== "all"}
              title={m.mode === "all" ? undefined : "Coming in a later update"}
              tabIndex={-1}
            >
              {m.label}
            </button>
          ))}
        </div>
        <div class="body">
          <div class="list" id="results" role="listbox" aria-label="Results">
            {groups.map((g) => (
              <div key={g.kind} class="group" role="group" aria-labelledby={`group-${g.kind}`}>
                <div class="group-title" id={`group-${g.kind}`} role="presentation">
                  {GROUP_TITLES[g.kind]}
                </div>
                {g.items.map((item) => {
                  index += 1;
                  const i = index;
                  const row = { item, kind: g.kind };
                  const on = current?.item.token === item.token;
                  return (
                    <div
                      key={item.token}
                      id={optionId(i)}
                      class="option"
                      role="option"
                      aria-selected={on ? "true" : "false"}
                      onPointerDown={(e) => e.preventDefault()}
                      onPointerMove={() => {
                        if (!on) setSel(i);
                      }}
                      onClick={() => {
                        setSel(i);
                        open(row);
                      }}
                    >
                      <Tile row={row} />
                      <span class="title" dir="auto">
                        {item.title}
                      </span>
                      <span class="detail" dir="auto">
                        {item.detail}
                      </span>
                    </div>
                  );
                })}
              </div>
            ))}
          </div>
          {rows.length === 0 && (
            <p class="empty">{text.trim() === "" ? "Type to search apps, files, settings and commands." : "No results."}</p>
          )}
          {current && (
            <aside class="pane" aria-label="Details">
              <Tile row={current} big />
              <h2 class="pane-title" dir="auto">
                {current.item.title}
              </h2>
              <p class="pane-detail" dir="auto">
                {current.item.detail}
              </p>
              <p class="pane-kind">{KIND_LABELS[current.kind]}</p>
            </aside>
          )}
        </div>
        <div class="foot">
          <p class="notice" role="status">
            {notice}
          </p>
          {current && (
            <>
              <span class="hint">
                <kbd>Enter</kbd> {OPEN_LABELS[current.kind]}
              </span>
              <button
                type="button"
                class="actions"
                ref={actionsRef}
                aria-haspopup="menu"
                aria-expanded={menuOpen ? "true" : "false"}
                aria-controls={menuOpen ? "actions-menu" : undefined}
                onPointerDown={(e) => e.preventDefault()}
                onClick={() => setMenuOpen((o) => !o)}
              >
                Actions <kbd>Ctrl K</kbd>
              </button>
            </>
          )}
        </div>
        {menuOpen && current && (
          <Menu
            id="actions-menu"
            label="Actions"
            items={menuItems(current)}
            start="first"
            onClose={() => {
              setMenuOpen(false);
              focusField();
            }}
          />
        )}
      </div>
    </>
  );
}

const root = document.getElementById("root");
if (root) {
  render(<CommandBar />, root);
}
