// The lock page: a plain test page until Task 11 puts the real content here.
// Ink background, a heading, the plain words for what the password check
// said, and where the host should draw the native password field (the page
// never has a password input: the host draws the field above it).
import { render } from "preact";
import { useEffect, useState } from "preact/hooks";
import "../../lib/base.css";
import "./lock.css";
import type { LockAuthState } from "../../gen/LockAuthState";
import { call, on } from "../../lib/bridge";

// Mirrors pikko-signin-core's words.rs.
const WORDS = {
  wrong: "That password didn't work. Try again.",
  tooManyTries: "Too many tries. Wait a few minutes and try again.",
  needsNewPassword: "Your password has expired. Ask an administrator to reset it.",
  unavailable: "Pikko can't check passwords right now.",
  caps: "Caps Lock is on.",
};

function say(s: LockAuthState): string {
  switch (s.kind) {
    case "wrong":
      return WORDS.wrong;
    case "too_many_tries":
      return WORDS.tooManyTries;
    case "needs_new_password":
      return WORDS.needsNewPassword;
    case "unavailable":
      return WORDS.unavailable;
    case "checking":
      return "Checking…";
    default:
      return "";
  }
}

const SLOT = { x: 0, y: 0, width: 320, height: 40 };

function LockPage() {
  const [auth, setAuth] = useState<LockAuthState>({ kind: "idle" });
  const [caps, setCaps] = useState(false);
  useEffect(() => {
    const offAuth = on("lock_auth", (d) => setAuth(d.state));
    const offCaps = on("lock_caps", (d) => setCaps(d.on));
    const place = () => {
      // Not laid out yet (the window is still being sized): the resize event
      // comes later, and the host's own default spot holds the field until then.
      if (window.innerWidth < SLOT.width + 40 || window.innerHeight < SLOT.height + 40) {
        return;
      }
      const x = Math.max(0, Math.round((window.innerWidth - SLOT.width) / 2));
      const y = Math.max(0, Math.round(window.innerHeight / 2));
      call({
        call: "surface_set_native_slot",
        args: { slot: "password", rect: { ...SLOT, x, y } },
      }).catch(() => undefined);
    };
    call({ call: "surface_ready" }).then(place, () => undefined);
    window.addEventListener("resize", place);
    return () => {
      offAuth();
      offCaps();
      window.removeEventListener("resize", place);
    };
  }, []);
  return (
    <main class="lock" onClick={() => call({ call: "lock_focus_password" }).catch(() => undefined)}>
      <h1 class="lock-title">Locked</h1>
      <p class="lock-say" role="status">
        {say(auth)}
      </p>
      <p class="lock-caps">{caps ? WORDS.caps : ""}</p>
    </main>
  );
}

const root = document.getElementById("root");
if (root) {
  render(<LockPage />, root);
}
