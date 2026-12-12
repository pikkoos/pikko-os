// Two small helpers so a list of cards (the banners) can leave and move
// without a jump, and without animating anything but `opacity`, `scale` and
// `translate`:
//
// - useLeaving keeps a card that was dropped from the list for `ms`, marked
//   `leaving`, in the place it had, so its exit animation can play;
// - useSlide moves each card that stayed from where it was to where it is
//   (FLIP: the old offset as a `translate`, animated back to 0), so the
//   cards below a gone one glide up instead of snapping. It measures once
//   per change, in a layout effect, never per frame.
//
// Both do nothing under reduced motion (the card is dropped, the others
// jump), and read the durations and easing from tokens.css.
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { easing, millis, reducedMotion } from "./motion";

export interface Entry<T> {
  item: T;
  leaving: boolean;
}

/** `list`, plus for the exit time the items that just left it. */
export function useLeaving<T extends { id: number }>(list: T[]): Entry<T>[] {
  const prev = useRef<T[]>(list);
  const timers = useRef(new Set<number>());
  const [gone, setGone] = useState<{ item: T; after: number | null }[]>([]);

  useLayoutEffect(() => {
    const old = prev.current;
    prev.current = list;
    if (reducedMotion()) return;
    const ids = new Set(list.map((i) => i.id));
    const added = old
      .filter((o) => !ids.has(o.id))
      .map((item) => {
        let i = old.indexOf(item) - 1;
        while (i >= 0 && !ids.has(old[i]!.id)) i--;
        return { item, after: i >= 0 ? old[i]!.id : null };
      });
    if (added.length === 0) return;
    setGone((g) => [...g, ...added]);
    const t = window.setTimeout(() => {
      timers.current.delete(t);
      setGone((g) => g.filter((x) => !added.includes(x)));
    }, millis("--dur-fast") + 20);
    timers.current.add(t);
  }, [list]);
  useEffect(() => () => timers.current.forEach((t) => window.clearTimeout(t)), []);

  const out: Entry<T>[] = list.map((item) => ({ item, leaving: false }));
  for (const g of gone) {
    if (list.some((i) => i.id === g.item.id)) continue;
    const at = g.after === null ? 0 : out.findIndex((e) => e.item.id === g.after) + 1;
    out.splice(at, 0, { item: g.item, leaving: true });
  }
  return out;
}

/** Glides the children of `box` matching `selector` to their new places.
 * `ids` names them in order (so a card is followed, not a position) and
 * changes whenever the list does. */
export function useSlide(box: { current: HTMLElement | null }, selector: string, ids: string) {
  const tops = useRef(new Map<string, number>());
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const names = ids.split(",");
    const now = new Map<string, number>();
    el.querySelectorAll<HTMLElement>(selector).forEach((child, i) => {
      const name = names[i] ?? String(i);
      const top = child.offsetTop;
      now.set(name, top);
      const was = tops.current.get(name);
      if (was !== undefined && was !== top && !reducedMotion() && !child.classList.contains("leaving")) {
        child.animate(
          { translate: [`0 ${was - top}px`, "0 0"] },
          { duration: millis("--dur-base"), easing: easing("--ease-standard"), fill: "backwards" },
        );
      }
    });
    tops.current = now;
  }, [ids]);
}
