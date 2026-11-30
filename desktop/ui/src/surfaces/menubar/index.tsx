// The menu bar, one per screen: the Pikko menu, the app in front, "Ask to
// change", then the AI indicator, Wi-Fi, battery, clock and the control
// centre. The host sends its state (`menu_bar`, `indicator`, `a11y` events)
// once this page says it is ready; names of apps, windows and networks are
// outside text and go into the page as text nodes only.
//
// The surface is 32 px tall. While the menu or the About card is open it
// asks the host for room below the bar and takes clicks only on the bar and
// the popup; when they close it gives the room and the clicks back.
import { render } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "./menubar.css";
import { call, on } from "../../lib/bridge";
import type { Event } from "../../gen/Event";
import type { IndicatorView } from "../../gen/IndicatorView";
import type { Rect } from "../../gen/Rect";
import type { ShellTarget } from "../../gen/ShellTarget";
import { INDICATOR_OFF, Indicator } from "../../lib/components/Indicator";
import { Icon, PikkoMark, WifiIcon } from "../../lib/components/Icon";
import { Menu } from "../../lib/components/Menu";
import { MenuButton } from "../../lib/components/MenuButton";

type BarState = Extract<Event, { event: "menu_bar" }>["data"];
type Popup = { kind: "menu"; start: "first" | "last" } | { kind: "about"; name: string; version: string };

const BAR_HEIGHT = 32;
const MENU_ID = "pikko-menu";

const EMPTY: BarState = { front_app: null, front_detail: null, clock: "", wifi: null, wired: false, battery: null };

/** The glass behind the bar: this screen's blurred wallpaper slice, at the
 * host's latest `glass` version (a new version is a new picture). */
function glassUrl(version: number): string | null {
  const output = new URLSearchParams(location.search).get("output");
  if (!output || !/^[A-Za-z0-9_-]{1,64}$/.test(output)) return null;
  const url = `../glass/${output}/menubar.png`;
  return version > 0 ? `${url}?v=${version}` : url;
}

function open(target: ShellTarget): Promise<unknown> {
  return call({ call: "shell_open", args: { target } }).catch(() => undefined);
}

function MenuBar() {
  const [bar, setBar] = useState<BarState>(EMPTY);
  const [indicator, setIndicator] = useState<IndicatorView>(INDICATOR_OFF);
  const [popup, setPopup] = useState<Popup | null>(null);
  const [glassVersion, setGlassVersion] = useState(0);
  const markRef = useRef<HTMLButtonElement>(null);
  const popupRef = useRef<HTMLDivElement>(null);
  const grown = useRef(false);

  useEffect(() => {
    const offs = [
      on("menu_bar", setBar),
      on("indicator", (d) => setIndicator(d.state)),
      on("glass", (d) => setGlassVersion(d.version)),
      on("a11y", (d) => {
        document.documentElement.classList.toggle("reduce-motion", d.reduce_motion);
        document.documentElement.classList.toggle("high-contrast", d.high_contrast);
      }),
    ];
    call({ call: "surface_ready" }).catch(() => undefined);
    return () => offs.forEach((off) => off());
  }, []);

  // Room and clicks for the popup while it is open; the bar alone after.
  useLayoutEffect(() => {
    const barRect: Rect = { x: 0, y: 0, width: window.innerWidth, height: BAR_HEIGHT };
    const el = popupRef.current;
    if (popup && el) {
      const r = el.getBoundingClientRect();
      const popupRect: Rect = {
        x: Math.floor(r.left),
        y: Math.floor(r.top),
        width: Math.ceil(r.width),
        height: Math.ceil(r.height),
      };
      grown.current = true;
      void call({ call: "surface_request_height", args: { px: Math.ceil(r.bottom) + 16 } }).catch(() => undefined);
      void call({ call: "surface_set_input_rects", args: { rects: [barRect, popupRect] } }).catch(() => undefined);
    } else if (grown.current) {
      grown.current = false;
      void call({ call: "surface_set_input_rects", args: { rects: [barRect] } }).catch(() => undefined);
      void call({ call: "surface_request_height", args: { px: BAR_HEIGHT } }).catch(() => undefined);
    }
  }, [popup]);

  // A click anywhere else on the bar, Escape, or the surface losing focus
  // closes it. Set up as soon as it is drawn, so no key slips past.
  useLayoutEffect(() => {
    if (!popup) return;
    const outside = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!popupRef.current?.contains(t) && !markRef.current?.contains(t)) setPopup(null);
    };
    const blur = () => setPopup(null);
    // Escape closes it wherever focus is (a click on a button may leave
    // focus on the page itself).
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        setPopup(null);
        markRef.current?.focus();
      }
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", escape);
    window.addEventListener("blur", blur);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", escape);
      window.removeEventListener("blur", blur);
    };
  }, [popup]);

  const close = () => {
    setPopup(null);
    markRef.current?.focus();
  };

  const about = async () => {
    setPopup(null);
    const info = (await open("about")) as { name?: unknown; version?: unknown } | undefined;
    if (typeof info?.name === "string" && typeof info.version === "string") {
      setPopup({ kind: "about", name: info.name, version: info.version });
    } else {
      markRef.current?.focus();
    }
  };

  const logOut = () => {
    setPopup(null);
    void call({ call: "power_request", args: { action: "log_out" } }).catch(() => undefined);
  };

  const onMarkKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setPopup({ kind: "menu", start: e.key === "ArrowDown" ? "first" : "last" });
    }
  };

  const menuOpen = popup?.kind === "menu";
  const glass = glassUrl(glassVersion);
  const front = bar.front_app ?? "Desktop";
  const wifiName = bar.wifi ? `Wi-Fi: ${bar.wifi.ssid || "hidden network"}` : "Wi-Fi: not connected";
  const network = bar.wired ? (
    <MenuButton class="wired" aria-label="Connected by cable" onClick={() => void open("control_centre")}>
      <Icon name="cable" />
    </MenuButton>
  ) : (
    <MenuButton
      class={bar.wifi ? "wifi" : "wifi off"}
      aria-label={wifiName}
      title={bar.wifi?.ssid || undefined}
      onClick={() => void open("control_centre")}
    >
      <WifiIcon strength={bar.wifi ? bar.wifi.strength : null} />
    </MenuButton>
  );

  return (
    <>
      <header class="bar">
        <div class="glass" aria-hidden="true" style={glass ? { backgroundImage: `url(${glass})` } : undefined} />
        <div class="side left">
          <MenuButton
            class="mark"
            btnRef={markRef}
            aria-label="Pikko menu"
            aria-haspopup="menu"
            aria-expanded={menuOpen ? "true" : "false"}
            aria-controls={menuOpen ? MENU_ID : undefined}
            onClick={() => setPopup(menuOpen ? null : { kind: "menu", start: "first" })}
            onKeyDown={onMarkKey}
          >
            <PikkoMark />
          </MenuButton>
          <h1 class="front" data-part="front-app" dir="auto" title={bar.front_detail ?? undefined}>
            {front}
          </h1>
          <MenuButton onClick={() => void open("ask_bar")}>Ask to change</MenuButton>
        </div>
        <div class="side right">
          <Indicator state={indicator} />
          {network}
          {bar.battery && (
            <span
              class="battery"
              data-part="battery"
              role="img"
              aria-label={`Battery ${bar.battery.percent}%${bar.battery.charging ? ", charging" : ""}`}
            >
              {bar.battery.charging && <Icon name="bolt" size={12} />}
              {`${bar.battery.percent}%`}
            </span>
          )}
          <MenuButton class="clock" onClick={() => void open("notifications")}>
            {bar.clock}
          </MenuButton>
          <MenuButton aria-label="Control centre" onClick={() => void open("control_centre")}>
            <Icon name="control" />
          </MenuButton>
        </div>
      </header>
      {popup && (
        <div class="popup" ref={popupRef}>
          {popup.kind === "menu" ? (
            <Menu
              id={MENU_ID}
              label="Pikko menu"
              start={popup.start}
              onClose={close}
              items={[
                { label: "About", onSelect: () => void about() },
                { label: "Log out", onSelect: logOut },
              ]}
            />
          ) : (
            <AboutCard name={popup.name} version={popup.version} onClose={close} />
          )}
        </div>
      )}
    </>
  );
}

function AboutCard({ name, version, onClose }: { name: string; version: string; onClose(): void }) {
  const done = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => done.current?.focus(), []);
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  };
  return (
    <div class="about" role="dialog" aria-label="About Pikko OS" onKeyDown={onKeyDown}>
      <PikkoMark size={40} />
      <p class="about-name">{name}</p>
      <p class="about-version">{`Version ${version}`}</p>
      <button type="button" class="about-done" ref={done} onClick={onClose}>
        Done
      </button>
    </div>
  );
}

const root = document.getElementById("root");
if (root) {
  render(<MenuBar />, root);
}
