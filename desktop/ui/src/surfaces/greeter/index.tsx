// The greeter's plain test page (SP3 Task 14; the designed screen is Task 15).
// It lists the people, shows the host's own words for the password check and
// notices, leaves a place for the host's native password field (this page has
// no password input), and offers power, accessibility and "Forgot password?".
// Everything shown is the host's text, as text nodes only.
import { render } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import "../../lib/base.css";
import "./greeter.css";
import type { AccessSetting } from "../../gen/AccessSetting";
import type { GreeterPowerAction } from "../../gen/GreeterPowerAction";
import type { GreeterState } from "../../gen/GreeterState";
import type { LockAuthState } from "../../gen/LockAuthState";
import { call, on } from "../../lib/bridge";
import { Button } from "../../lib/components/Button";

// Mirrors pikko-signin-core's words.rs.
const WRONG = "That password didn't work. Try again.";
const SLOT_WIDTH = 320;
const SLOT_HEIGHT = 40;

const EMPTY: GreeterState = {
  users: [],
  selected: null,
  auth: { kind: "idle" },
  notice: null,
  wifi: null,
  battery: null,
  access: { screen_reader: false, bigger_text: false, high_contrast: false },
  forgot_steps: null,
  layout: null,
};

function say(s: LockAuthState): string {
  switch (s.kind) {
    case "wrong":
      return WRONG;
    case "too_many_tries":
      return "Too many tries. Wait a few minutes and try again.";
    case "needs_new_password":
      return "Your password has expired. Ask an administrator to reset it.";
    case "unavailable":
      return "Pikko can't check passwords right now.";
    case "checking":
      return "Checking…";
    default:
      return "";
  }
}

const ACCESS: { setting: AccessSetting; label: string }[] = [
  { setting: "bigger_text", label: "Bigger text" },
  { setting: "high_contrast", label: "High contrast" },
  { setting: "screen_reader", label: "Screen reader" },
];
const POWER: { action: GreeterPowerAction; label: string }[] = [
  { action: "sleep", label: "Sleep" },
  { action: "restart", label: "Restart" },
  { action: "shut_down", label: "Shut down" },
];

function GreeterPage() {
  const [s, setS] = useState<GreeterState>(EMPTY);
  const slot = useRef<HTMLDivElement>(null);
  const placed = useRef("");

  useEffect(() => {
    const offState = on("greeter", (d) => setS(d));
    const offA11y = on("a11y", (d) => {
      const root = document.documentElement;
      root.style.fontSize = `${Math.round(d.text_scale * 100)}%`;
      root.dataset.contrast = d.high_contrast ? "high" : "normal";
    });
    const place = () => {
      const el = slot.current;
      if (!el) return;
      if (window.innerWidth < SLOT_WIDTH + 40 || window.innerHeight < 400) return;
      const r = el.getBoundingClientRect();
      const rect = {
        x: Math.round(r.x),
        y: Math.round(r.y),
        width: Math.round(r.width),
        height: Math.round(r.height),
      };
      const key = JSON.stringify(rect);
      if (key === placed.current) return;
      placed.current = key;
      call({ call: "surface_set_native_slot", args: { slot: "password", rect } }).catch(() => {
        placed.current = "";
      });
    };
    call({ call: "surface_ready" }).then(place, () => undefined);
    window.addEventListener("resize", place);
    const ro = new ResizeObserver(place);
    ro.observe(document.body);
    if (slot.current) ro.observe(slot.current);
    return () => {
      offState();
      offA11y();
      window.removeEventListener("resize", place);
      ro.disconnect();
    };
  }, []);

  const ignore = () => undefined;
  const selected = s.users.find((u) => u.uid === s.selected) ?? null;

  return (
    <main class="greeter">
      <h1 class="sr-only">Sign in</h1>
      {s.notice && (
        <p class="notice" data-part="notice" role="status">
          {s.notice}
        </p>
      )}

      {selected === null ? (
        <ul class="people" data-part="people">
          {s.users.map((u) => (
            <li key={u.uid}>
              <Button
                class="person"
                data-part="person"
                data-signed-in={u.signed_in ? "true" : "false"}
                onClick={() => call({ call: "greeter_select", args: { uid: u.uid } }).catch(ignore)}
              >
                {u.avatar ? <img src={u.avatar} alt="" width="48" height="48" /> : <span class="avatar" aria-hidden="true" />}
                <span class="name">{u.display}</span>
                {u.signed_in && <span class="badge">Signed in</span>}
              </Button>
            </li>
          ))}
        </ul>
      ) : (
        <section class="password" data-part="password">
          <h2 data-part="who">{selected.display}</h2>
          <div class="pw-slot" data-part="password-slot" ref={slot} style={{ width: `${SLOT_WIDTH}px`, height: `${SLOT_HEIGHT}px` }} />
          <p class="say" data-part="auth-say" role="status">
            {say(s.auth)}
          </p>
          <div class="row">
            {s.users.length > 1 && (
              <Button data-part="back" onClick={() => call({ call: "greeter_back" }).catch(ignore)}>
                Back
              </Button>
            )}
            <Button
              data-part="forgot"
              onClick={() => call({ call: "greeter_forgot", args: { open: s.forgot_steps === null } }).catch(ignore)}
            >
              Forgot password?
            </Button>
          </div>
          {s.forgot_steps && (
            <ol class="forgot" data-part="forgot-steps">
              {s.forgot_steps.map((t, i) => (
                <li key={i}>{t}</li>
              ))}
            </ol>
          )}
        </section>
      )}

      <footer class="corner">
        <span data-part="status">
          {s.wifi ? `Wi-Fi: ${s.wifi.ssid}` : ""}
          {s.battery ? ` Battery ${s.battery.percent}%${s.battery.charging ? " (charging)" : ""}` : ""}
          {s.layout ? ` Keyboard: ${s.layout}` : ""}
        </span>
        <div class="row" data-part="access">
          {ACCESS.map((a) => {
            const on_ = s.access[a.setting];
            return (
              <Button
                key={a.setting}
                data-part={`access-${a.setting}`}
                aria-pressed={on_ ? "true" : "false"}
                onClick={() => call({ call: "greeter_access", args: { setting: a.setting, on: !on_ } }).catch(ignore)}
              >
                {a.label}
              </Button>
            );
          })}
        </div>
        <div class="row" data-part="power">
          {POWER.map((p) => (
            <Button
              key={p.action}
              data-part={`power-${p.action}`}
              onClick={() => call({ call: "greeter_power", args: { action: p.action } }).catch(ignore)}
            >
              {p.label}
            </Button>
          ))}
        </div>
      </footer>
    </main>
  );
}

const root = document.getElementById("root");
if (root) {
  render(<GreeterPage />, root);
}
