// Notification banners (board: Main): at the top right of the main screen,
// at most three, oldest first, as the host sends them (`banners`). The
// surface takes clicks only on the cards: after each change the page tells
// the host where they are (surface_set_input_rects) and how tall it must be
// (surface_request_height); the rest of it lets clicks through.
//
// Notification text is outside text: text nodes only (see Notification).
import { render } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "../../lib/notification.css";
import "./banners.css";
import { call, on } from "../../lib/bridge";
import type { NotificationView } from "../../gen/NotificationView";
import type { Rect } from "../../gen/Rect";
import { Notification } from "../../lib/components/Notification";

/** Room below the last card (its shadow). */
const BOTTOM_ROOM = 24;

/** A card's place in the surface: its layout box, so the slide-in
 * animation (a transform) doesn't move where it takes clicks. */
function rectOf(stack: HTMLElement, el: HTMLElement): Rect {
  const s = stack.getBoundingClientRect();
  return {
    x: Math.floor(s.left + el.offsetLeft),
    y: Math.floor(s.top + el.offsetTop),
    width: Math.ceil(el.offsetWidth),
    height: Math.ceil(el.offsetHeight),
  };
}

function Banners() {
  const [list, setList] = useState<NotificationView[]>([]);
  const stackRef = useRef<HTMLDivElement>(null);
  const last = useRef("");

  useEffect(() => {
    const offs = [
      on("banners", (d) => setList(d)),
      on("a11y", (d) => {
        document.documentElement.classList.toggle("reduce-motion", d.reduce_motion);
        document.documentElement.classList.toggle("high-contrast", d.high_contrast);
      }),
    ];
    call({ call: "surface_set_input_rects", args: { rects: [] } }).catch(() => undefined);
    call({ call: "surface_ready" }).catch(() => undefined);
    return () => offs.forEach((off) => off());
  }, []);

  // Where the cards are, whenever that changes (new cards, fonts, wrapping).
  useLayoutEffect(() => {
    const stack = stackRef.current;
    if (!stack) return;
    const report = () => {
      const cards = Array.from(stack.querySelectorAll<HTMLElement>(".note"));
      const rects = cards.map((c) => rectOf(stack, c));
      const key = JSON.stringify(rects);
      if (key === last.current) return;
      last.current = key;
      call({ call: "surface_set_input_rects", args: { rects } }).catch(() => undefined);
      const bottom = rects.reduce((b, r) => Math.max(b, r.y + r.height), 0);
      if (bottom > 0) {
        call({ call: "surface_request_height", args: { px: bottom + BOTTOM_ROOM } }).catch(() => undefined);
      }
    };
    report();
    const ro = new ResizeObserver(report);
    ro.observe(stack);
    return () => ro.disconnect();
  }, [list]);

  const act = (id: number, action: string) => {
    call({ call: "notify_action", args: { id, action } }).catch(() => undefined);
  };
  const dismiss = (id: number) => {
    setList((l) => l.filter((n) => n.id !== id));
    call({ call: "notify_dismiss", args: { id } }).catch(() => undefined);
  };

  return (
    <div class="stack" ref={stackRef} role="status" aria-label="Notifications">
      {list.map((n) => (
        <Notification key={n.id} n={n} showApp protect onAction={act} onDismiss={dismiss} />
      ))}
    </div>
  );
}

const root = document.getElementById("root");
if (root) {
  render(<Banners />, root);
}
