"""Pikko's Firefox files against a real Firefox (desktop/docker/firefox.Dockerfile).

Starts Firefox ESR headless on a new profile with the pikko-browser .deb installed,
then over WebDriver BiDi (Firefox's own remote protocol) checks that:
  - the policy file is read: every policy in it is active, none has an error;
  - both add-ons are force-installed and enabled (Pikko page tools, Pikko theme);
  - the add-on reaches the native-messaging host (the same call the popup makes)
    and the host answers: with no agentd, the assistant is "off";
  - the host refuses a message it doesn't know.
Prints "FIREFOX TEST OK" and exits 0 only if all of them pass.
"""

import json
import os
import subprocess
import sys
import tempfile
import time

import websocket

POLICIES = "/etc/firefox/policies/policies.json"
HOST = "org.pikkoos.browser_host"
ADDON = "browser@pikkoos.org"
THEME = "theme@pikkoos.org"
# The add-on's internal id is random per profile unless set before it installs.
ADDON_UUID = "6f1f6b4e-3c1a-4b8e-9a51-5d0c1a2b7e01"
PORT = 9222

failures = []


def check(ok, what, got=None):
    if ok:
        print(f"ok   {what}")
    else:
        print(f"FAIL {what}" + (f": {got!r}" if got is not None else ""))
        failures.append(what)


class Bidi:
    def __init__(self, url):
        # No Origin header: Firefox's remote agent refuses one that isn't its own.
        self.ws = websocket.create_connection(url, timeout=60, suppress_origin=True)
        self.next = 0

    def call(self, method, **params):
        self.next += 1
        self.ws.send(json.dumps({"id": self.next, "method": method, "params": params}))
        while True:
            msg = json.loads(self.ws.recv())
            if msg.get("id") != self.next:
                continue  # an event
            if msg.get("type") == "error":
                raise RuntimeError(f"{method}: {msg.get('error')}: {msg.get('message')}")
            return msg["result"]

    def evaluate(self, context, expression):
        r = self.call(
            "script.evaluate",
            expression=expression,
            target={"context": context},
            awaitPromise=True,
        )
        if r.get("type") == "exception":
            raise RuntimeError(r["exceptionDetails"].get("text"))
        return r["result"].get("value")


def main():
    # The installed files.
    with open(POLICIES, encoding="utf-8") as f:
        wanted = sorted(json.load(f)["policies"])
    manifest_path = f"/usr/lib/mozilla/native-messaging-hosts/{HOST}.json"
    with open(manifest_path, encoding="utf-8") as f:
        manifest = json.load(f)
    check(manifest.get("allowed_extensions") == [ADDON], "only Pikko's add-on may use the host",
          manifest.get("allowed_extensions"))
    check(os.access(manifest.get("path", ""), os.X_OK), "the host program is installed", manifest.get("path"))

    profile = tempfile.mkdtemp(prefix="pikko-ff-")
    with open(os.path.join(profile, "user.js"), "w", encoding="utf-8") as f:
        f.write('user_pref("xpinstall.signatures.required", false);\n')
        f.write('user_pref("extensions.webextensions.uuids", %s);\n' % json.dumps(json.dumps({ADDON: ADDON_UUID})))
        f.write('user_pref("browser.shell.checkDefaultBrowser", false);\n')
    log = open(os.path.join(profile, "firefox.log"), "w+", encoding="utf-8")
    ff = subprocess.Popen(
        ["firefox-esr", "--headless", "--no-remote", "--profile", profile,
         f"--remote-debugging-port={PORT}", "about:blank"],
        stdout=log, stderr=subprocess.STDOUT,
    )
    try:
        bidi = None
        for _ in range(120):
            try:
                bidi = Bidi(f"ws://127.0.0.1:{PORT}/session")
                break
            except OSError:
                time.sleep(0.5)
        if bidi is None:
            raise RuntimeError("Firefox's remote agent never answered")
        bidi.call("session.new", capabilities={})
        ctx = bidi.call("browsingContext.getTree")["contexts"][0]["context"]

        # The policy file: every policy active, no errors.
        bidi.call("browsingContext.navigate", context=ctx, url="about:policies", wait="complete")
        active = bidi.evaluate(ctx, "document.getElementById('activeContent').innerText")
        missing = [p for p in wanted if p not in (active or "")]
        check(not missing, "every policy in policies.json is active", missing)
        errors = bidi.evaluate(ctx, "(() => { const e = document.getElementById('category-errors');"
                                    " return e && !e.hidden ? 'errors listed' : 'none'; })()")
        check(errors == "none", "about:policies lists no policy errors", errors)

        # The add-ons: force-installed by the policy, so they arrive soon after start.
        page = f"moz-extension://{ADDON_UUID}/popup.html"
        loaded = False
        for _ in range(30):
            try:
                bidi.call("browsingContext.navigate", context=ctx, url=page, wait="complete")
                if bidi.evaluate(ctx, "typeof browser") == "object":
                    loaded = True
                    break
            except RuntimeError:
                pass
            time.sleep(1)
        check(loaded, "Pikko page tools is installed and its popup page loads")
        if loaded:
            status = bidi.evaluate(ctx, f"browser.runtime.sendNativeMessage('{HOST}', {{type: 'status'}})"
                                        ".then(r => JSON.stringify(r))")
            check(status and json.loads(status) == {"type": "status", "assistant": "off"},
                  "the add-on reaches the host, which says the assistant is off (no agentd here)", status)
            other = bidi.evaluate(ctx, f"browser.runtime.sendNativeMessage('{HOST}', {{type: 'run', cmd: 'ls'}})"
                                       ".then(r => JSON.stringify(r))")
            check(other and json.loads(other).get("type") == "error",
                  "the host refuses a message it doesn't know", other)
        bidi.call("session.end")
    finally:
        ff.terminate()
        try:
            ff.wait(timeout=20)
        except subprocess.TimeoutExpired:
            ff.kill()

    # Both add-ons, enabled, as Firefox recorded them.
    try:
        with open(os.path.join(profile, "extensions.json"), encoding="utf-8") as f:
            addons = {a["id"]: a for a in json.load(f)["addons"]}
    except (OSError, ValueError, KeyError) as e:
        addons = {}
        check(False, "Firefox wrote its add-on list", str(e))
    for aid, name in ((ADDON, "Pikko page tools"), (THEME, "the Pikko theme")):
        a = addons.get(aid, {})
        check(a.get("active") is True, f"{name} is installed and enabled",
              {k: a.get(k) for k in ("active", "userDisabled", "appDisabled", "location")} if a else "not installed")

    if failures:
        log.seek(0)
        print("--- firefox log (last 40 lines)")
        print("".join(log.readlines()[-40:]))
        print(f"FIREFOX TEST FAILED ({len(failures)})")
        return 1
    print("FIREFOX TEST OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
