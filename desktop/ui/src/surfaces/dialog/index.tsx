// The dialog surface: small cards the shell shows by itself. The first-plug
// card (`first_plug`, firstplug.tsx), centred on a monitor plugged in for
// the first time; or, opened with `?kind=toast`, the unplug toast (`toast`,
// toast.tsx) at the bottom of the main display. Only the part of the
// surface the card covers takes clicks; Esc closes the card (the host sees
// Esc first too). The toast never has the keyboard.
import { render } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "./dialog.css";
import { call, on } from "../../lib/bridge";
import type { FirstPlugView } from "../../gen/FirstPlugView";
import { FirstPlug } from "./firstplug";
import { Toast } from "./toast";

const IS_TOAST = new URLSearchParams(location.search).get("kind") === "toast";

function Dialog() {
  const [plug, setPlug] = useState<FirstPlugView | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const cardRef = useRef<HTMLDivElement>(null);
  const last = useRef("");

  useEffect(() => {
    const offs = [
      on("first_plug", (d) => {
        if (!IS_TOAST) setPlug(d);
      }),
      on("toast", (d) => {
        if (IS_TOAST) setToast(d.text);
      }),
      on("a11y", (d) => {
        document.documentElement.classList.toggle("reduce-motion", d.reduce_motion);
        document.documentElement.classList.toggle("high-contrast", d.high_contrast);
      }),
    ];
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !IS_TOAST) {
        e.preventDefault();
        call({ call: "surface_close" }).catch(() => undefined);
      }
    };
    window.addEventListener("keydown", onKey);
    call({ call: "surface_set_input_rects", args: { rects: [] } }).catch(() => undefined);
    call({ call: "surface_ready" }).catch(() => undefined);
    return () => {
      offs.forEach((off) => off());
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  // Clicks land on the card only, wherever it is and however tall.
  useLayoutEffect(() => {
    const card = cardRef.current;
    if (!card) return;
    const report = () => {
      const r = card.getBoundingClientRect();
      const rects = [
        {
          x: Math.floor(r.left),
          y: Math.floor(r.top),
          width: Math.ceil(r.width),
          height: Math.ceil(r.height),
        },
      ];
      const key = JSON.stringify(rects);
      if (key === last.current) return;
      last.current = key;
      call({ call: "surface_set_input_rects", args: { rects } }).catch(() => undefined);
    };
    report();
    const ro = new ResizeObserver(report);
    ro.observe(card);
    return () => ro.disconnect();
  }, [plug !== null, toast !== null]);

  if (IS_TOAST) return toast === null ? null : <Toast text={toast} cardRef={cardRef} />;
  if (!plug) return null;
  return <FirstPlug view={plug} cardRef={cardRef} />;
}

const root = document.getElementById("root");
if (root) {
  render(<Dialog />, root);
}
