// The test page (test-hooks builds only). Peach until its surface_ready call
// is answered, then ink: the rig's centre-pixel check proves the round trip.
// With ?probe=noload it then tries to load things from outside pikko://, all
// of which the host and the CSP must refuse.
import { render } from "preact";
import { useEffect, useState } from "preact/hooks";
import "../../lib/base.css";
import "./testpage.css";
import { call } from "../../lib/bridge";

type State = "waiting" | "ready" | "failed";

const probe = new URLSearchParams(location.search).get("probe");

function runNoloadProbes(): void {
  fetch("https://example.com").catch(() => undefined);
  const img = document.createElement("img");
  img.className = "testpage-probe";
  img.alt = "";
  img.src = "http://10.0.2.2/x.png";
  document.body.append(img);
  window.open("pikko://shell/dock/");
  location.assign("file:///etc/passwd");
  setTimeout(() => location.assign("http://10.0.2.2/"), 300);
}

function TestPage() {
  const [state, setState] = useState<State>("waiting");
  useEffect(() => {
    call({ call: "surface_ready" }).then(
      () => {
        setState("ready");
        if (probe === "noload") {
          runNoloadProbes();
        }
      },
      () => setState("failed"),
    );
  }, []);
  return (
    <main class={`testpage ${state}`}>
      <p class="testpage-label">Pikko test page: {state}</p>
    </main>
  );
}

const root = document.getElementById("root");
if (root) {
  render(<TestPage />, root);
}
