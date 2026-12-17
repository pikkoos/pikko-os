#!/usr/bin/env bash
# CC test: Plutos Browser's tools (Task 45d) in a live labwc session, with
# WebKit's sandbox on. The browser (built with test hooks) is driven through
# its test bus object, org.pikkoos.BrowserTest1 (src/test_hooks.rs): `Call`
# sends a chrome call as the chrome page would, `State` is the last
# browser_state, `Eval` runs a check in the tab, `Views` lists the window's
# web views. A local server (below) serves the pages. The browser gets a home
# of its own, so ~/Downloads and the profile start empty.
#   download_lists_in_downloads        a free name in ~/Downloads, no .part left, names only in the state
#   pdf_opens_in_viewer                a PDF the person opens is downloaded, then handed to the PDF app
#   reader_runs_in_its_own_world       the page's scripts see no Readability
#   reader_never_loads_in_the_chrome_context
#   reader_page_runs_no_script         scripts are off for the article, on again after it
#   find_highlights_and_counts
#   location_asks_then_remembers       asked per exact origin; remembered only when ticked
#   menu_over_the_page_is_not_in_the_page
# shellcheck source-path=SCRIPTDIR
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
set -euo pipefail
cd "$(dirname "$0")/../../.."
# This test needs no Plutos labwc patch: Ubuntu's labwc, the plain socket.
unset RIG_LABWC RIG_TRUSTED
# shellcheck source=../rig/rig.sh
. desktop/docker/rig/rig.sh
# shellcheck source=../session-tests/shell.sh
. desktop/docker/session-tests/shell.sh
trap 'bt_down' EXIT

shell_ui_ready
if [ ! -f "$PIKKO_UI_DIST/apps/browser/popover/index.html" ]; then
  echo "t_browser_tools: the UI build has no browser popover; run desktop/docker/ui-run.sh npm run build:test" >&2
  exit 1
fi
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo build -q --manifest-path desktop/Cargo.toml -p pikko-browser --features test-hooks
BIN="$PWD/desktop/target/debug/pikko-browser"

T="$(mktemp -d /tmp/browser-tools.XXXXXX)"
SERVER_PID=""
bt_down() {
  [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null || true
  rig_down
}

fail() {
  echo "FAIL: $*" >&2
  echo "--- browser log (last 60 lines)" >&2
  tail -n 60 "$T/browser.log" >&2 || true
  exit 1
}

# ----- the pages -------------------------------------------------------------
cat >"$T/pages.py" <<'PY'
import http.server, socketserver, sys

PARA = ("Plutos Browser reads this article in a world of its own. " * 12).strip()
ARTICLE = f"""<!doctype html><html><head><meta charset="utf-8"><title>Plutos test article</title>
<script>document.documentElement.dataset.page = "ran";</script></head>
<body><nav><a href="/">Home</a> <a href="/more">More</a></nav>
<article><h1>Plutos test article</h1>
<p>{PARA}</p><p>{PARA}</p>
<p><img src="/missing.png" onerror="document.body.dataset.ran = 'yes'" alt="A picture that is not there"></p>
<script>document.body.dataset.ran = "yes";</script>
<p>{PARA}</p><p>{PARA}</p></article>
<footer>Footer links</footer></body></html>"""
PLAIN = """<!doctype html><html><head><meta charset="utf-8"><title>Plain</title></head>
<body><p>apple banana apple cherry Apple</p><p>Nothing else here.</p></body></html>"""
WHERE = """<!doctype html><html><head><meta charset="utf-8"><title>waiting</title></head><body>
<p>Where are you?</p><script>
navigator.permissions.query({name: "geolocation"}).then((s) => { document.documentElement.dataset.perm = s.state; });
navigator.geolocation.getCurrentPosition(() => { document.title = "located"; }, (e) => { document.title = "error " + e.code; });
</script></body></html>"""
PDF = (b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n"
       b"3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n")

class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def send(self, body, kind, extra=()):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        for k, v in extra:
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        p = self.path.split("?")[0]
        if p == "/article":
            self.send(ARTICLE, "text/html; charset=utf-8")
        elif p == "/plain":
            self.send(PLAIN, "text/html; charset=utf-8")
        elif p == "/where":
            self.send(WHERE, "text/html; charset=utf-8")
        elif p == "/file":
            self.send("hello notes\n", "text/plain", [("Content-Disposition", 'attachment; filename="notes.txt"')])
        elif p == "/doc.pdf":
            self.send(PDF, "application/pdf")
        else:
            self.send_response(404)
            self.send_header("Content-Length", "0")
            self.end_headers()

class S(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True

s = S(("127.0.0.1", 0), H)
with open(sys.argv[1], "w") as f:
    f.write(str(s.server_address[1]))
s.serve_forever()
PY
python3 -I "$T/pages.py" "$T/port" &
SERVER_PID=$!
rig_wait '[ -s "$T/port" ]' 10 || fail "the page server did not start"
PORT="$(cat "$T/port")"
SITE="http://127.0.0.1:$PORT"

# ----- the browser's own home, and a stand-in for the PDF app ---------------
H="$T/home"
mkdir -p "$H/Downloads" "$H/.local/share/applications" "$H/.config" "$H/.cache"
printf 'old notes\n' >"$H/Downloads/notes.txt"
cat >"$T/fake-viewer.sh" <<SH
#!/bin/sh
printf '%s\n' "\$@" >>"$T/viewer-args"
SH
chmod +x "$T/fake-viewer.sh"
cat >"$H/.local/share/applications/plutos-test-viewer.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Test viewer
Exec=$T/fake-viewer.sh %f
MimeType=application/pdf;
DESKTOP
printf '[Default Applications]\napplication/pdf=plutos-test-viewer.desktop\n' >"$H/.config/mimeapps.list"
SITES="$H/.local/share/pikko/browser/sites.sqlite"

# ----- driving it ------------------------------------------------------------
bt() {
  python3 -I - "$@" <<'PY'
import sys

import dbus

method, args = sys.argv[1], sys.argv[2:]
bus = dbus.SessionBus()
o = bus.get_object("org.pikkoos.Browser", "/org/pikkoos/BrowserTest1")
out = getattr(dbus.Interface(o, "org.pikkoos.BrowserTest1"), method)(*args, timeout=60)
print(str(out))
PY
}
# A Python expression over the state's data `s` (and the views `v`).
st() {
  bt State | python3 -I -c 'import json, sys; e = json.load(sys.stdin); s = e["data"]; print(eval(sys.argv[1]))' "$1"
}
views() {
  bt Views | python3 -I -c 'import json, sys; v = json.load(sys.stdin); print(eval(sys.argv[1]))' "$1"
}
call() {
  local reply
  reply="$(bt Call "{\"id\":1,\"body\":$1}")"
  case "$reply" in *'"err"'*) [ "$(python3 -I -c 'import json,sys; print(json.loads(sys.argv[1]).get("err"))' "$reply")" = None ] || fail "call $1: $reply" ;; esac
}
ev() { bt Eval "$1" "$2"; }
go() {
  call "{\"call\":\"browser_navigate\",\"args\":{\"input\":\"$1\"}}"
  rig_wait "[ \"\$(st 's[\"tabs\"][0][\"url\"] == \"$1\" and not s[\"tabs\"][0][\"loading\"]')\" = True ]" 30 || fail "$1 did not load"
}
menu() { call "{\"call\":\"browser_menu\",\"args\":{\"item\":\"$1\"}}"; }

rig_up
rig_spawn env HOME="$H" XDG_DATA_HOME="$H/.local/share" XDG_CONFIG_HOME="$H/.config" \
  XDG_CACHE_HOME="$H/.cache" "$BIN" >"$T/browser.log" 2>&1
rig_wait 'rig_bus_has session org.pikkoos.Browser && [ -n "$(bt State)" ]' 60 || fail "the browser did not start"
rig_wait '[ "$(st "s[\"tabs\"][0][\"url\"]")" = about:blank ]' 30 || fail "no first page"

# ----- menu_over_the_page_is_not_in_the_page ---------------------------------
go "$SITE/plain"
before="$(ev '' 'document.documentElement.outerHTML.length + ":" + document.querySelectorAll("*").length')"
menu show
rig_wait '[ "$(st "s[\"tools\"][\"popover\"]")" = menu ]' 10 || fail "the menu did not open"
rig_wait '[ "$(views "[x[\"visible\"] for x in v if x[\"role\"] == \"popover\"]")" = "[True]" ]' 20 ||
  fail "no popover view shows: $(bt Views)"
rig_assert_eq "$(views '[x["context"] for x in v if x["role"] == "popover"][0]')" chrome "the popover is in the chrome's context"
rig_assert_eq "$(views '[x["uri"] for x in v if x["role"] == "popover"][0]')" "pikko://app/browser/popover/index.html" "the popover's page"
rig_assert_eq "$(views '[x["context"] for x in v if x["role"] == "page"][0]')" page "the page is in its own context"
# It lies over the page area, and the page never changed.
over='p = [x for x in v if x["role"] == "page"][0]; q = [x for x in v if x["role"] == "popover"][0]
print(q["y"] >= p["y"] and q["x"] >= p["x"] and q["x"] + q["w"] <= p["x"] + p["w"] + 1 and q["y"] + q["h"] <= p["y"] + p["h"] + 1)'
rig_assert_eq "$(bt Views | python3 -I -c "import json, sys; v = json.load(sys.stdin)
$over")" True "the popover lies over the page"
after="$(ev '' 'document.documentElement.outerHTML.length + ":" + document.querySelectorAll("*").length')"
rig_assert_eq "$after" "$before" "the menu put nothing into the page"
rig_assert_eq "$(ev '' 'document.querySelector("[role=menu]") === null')" true "no menu in the page"
menu close
rig_wait '[ "$(st "s[\"tools\"][\"popover\"]")" = None ]' 10 || fail "the menu did not close"
rig_assert_eq "$(views '[x["visible"] for x in v if x["role"] == "popover"]')" "[False]" "the popover is hidden"
echo "PASS menu_over_the_page_is_not_in_the_page"

# ----- find_highlights_and_counts --------------------------------------------
menu find
rig_wait '[ "$(st "s[\"tools\"][\"find\"] is not None")" = True ]' 10 || fail "no find bar"
call '{"call":"browser_find","args":{"text":"apple","backwards":false}}'
rig_wait '[ "$(st "(s[\"tools\"][\"find\"][\"count\"], s[\"tools\"][\"find\"][\"found\"])")" = "(3, True)" ]' 10 ||
  fail "find counted $(st 's["tools"]["find"]')"
# WebKit selects the match it shows (its highlight is drawn by the browser).
rig_assert_eq "$(ev '' 'window.getSelection().toString().toLowerCase()')" '"apple"' "the match is selected"
call '{"call":"browser_find","args":{"text":"durian","backwards":false}}'
rig_wait '[ "$(st "(s[\"tools\"][\"find\"][\"count\"], s[\"tools\"][\"find\"][\"found\"])")" = "(0, False)" ]' 10 ||
  fail "a missing word: $(st 's["tools"]["find"]')"
call '{"call":"browser_find","args":{"text":"","backwards":false}}'
rig_wait '[ "$(st "s[\"tools\"][\"find\"]")" = None ]' 10 || fail "the find bar did not close"
echo "PASS find_highlights_and_counts"

# ----- download_lists_in_downloads -------------------------------------------
call "{\"call\":\"browser_navigate\",\"args\":{\"input\":\"$SITE/file\"}}"
rig_wait '[ "$(st "[(d[\"name\"], d[\"state\"]) for d in s[\"tools\"][\"downloads\"]]")" = "[('"'"'notes (1).txt'"'"', '"'"'done'"'"')]" ]' 30 ||
  fail "downloads: $(st 's["tools"]["downloads"]')"
rig_assert_eq "$(cat "$H/Downloads/notes (1).txt")" "hello notes" "the download's bytes"
rig_assert_eq "$(cat "$H/Downloads/notes.txt")" "old notes" "the file already there is untouched"
[ -z "$(find "$H/Downloads" -name '*.part' -o -name '*.wkdownload')" ] || fail "a working file was left: $(ls -la "$H/Downloads")"
[ ! -x "$H/Downloads/notes (1).txt" ] || fail "a download is executable"
state_json="$(bt State)"
case "$state_json" in *"$H"* | *"/Downloads"*) fail "a path reached the chrome: $state_json" ;; esac
rig_assert_eq "$(st 's["tabs"][0]["url"]')" "$SITE/plain" "a download leaves the page where it was"
echo "PASS download_lists_in_downloads"

# ----- pdf_opens_in_viewer ----------------------------------------------------
call "{\"call\":\"browser_navigate\",\"args\":{\"input\":\"$SITE/doc.pdf\"}}"
rig_wait '[ -s "$T/viewer-args" ]' 30 || fail "the PDF app was not started: $(st 's["tools"]["downloads"]')"
rig_assert_eq "$(cat "$T/viewer-args")" "$H/Downloads/doc.pdf" "the PDF app got the downloaded file"
rig_assert_eq "$(head -c 8 "$H/Downloads/doc.pdf")" "%PDF-1.4" "the PDF's bytes"
rig_assert_eq "$(st '[d["name"] for d in s["tools"]["downloads"] if d["state"] == "done"]')" "['notes (1).txt', 'doc.pdf']" "both in the list"
echo "PASS pdf_opens_in_viewer"

# ----- reader_runs_in_its_own_world -------------------------------------------
go "$SITE/article"
rig_assert_eq "$(ev '' 'document.documentElement.dataset.page')" '"ran"' "the page's own script ran"
rig_assert_eq "$(bt ReaderParse)" '{"title":"Plutos test article"}' "Readability read the article"
rig_assert_eq "$(ev '' 'typeof Readability')" '"undefined"' "the page's world has no Readability"
rig_assert_eq "$(ev '' 'Object.keys(window).filter((k) => /readab/i.test(k)).length')" 0 "no Readability global in the page"
echo "t_browser_tools: in the reader world after the read, typeof Readability is $(ev plutos-reader 'typeof Readability')"
echo "PASS reader_runs_in_its_own_world"

# ----- reader_page_runs_no_script ---------------------------------------------
menu reader
rig_wait '[ "$(st "s[\"tools\"][\"reader\"] and not s[\"tabs\"][0][\"loading\"]")" = True ]' 20 || fail "no reader view"
rig_assert_eq "$(st 's["tabs"][0]["url"]')" "$SITE/article" "the tab keeps its address"
rig_assert_eq "$(views '[x["scripts"] for x in v if x["role"] == "page"][0]')" False "the page's scripts are off for the article"
rig_assert_eq "$(ev '' 'document.querySelector("meta[http-equiv=Content-Security-Policy]") !== null')" true "the article's policy"
sleep 1
rig_assert_eq "$(ev '' 'document.body.dataset.ran ?? null')" null "no script ran in the article"
rig_assert_eq "$(ev '' 'document.documentElement.dataset.page ?? null')" null "the page's script is not in the article"
echo "PASS reader_page_runs_no_script"

# ----- reader_never_loads_in_the_chrome_context -------------------------------
rig_assert_eq "$(views '[(x["context"], x["uri"]) for x in v if x["role"] == "page"][0]')" "('page', '$SITE/article')" "the article is in the tab's own view"
rig_assert_eq "$(views '[x["uri"] for x in v if x["role"] == "chrome"][0]')" "pikko://app/browser/index.html" "the chrome is unchanged"
rig_assert_eq "$(views 'all(x["uri"].startswith("pikko://app/browser/") for x in v if x["role"] != "page")')" True "no chrome view holds the article"
# Scripts are on again with the next navigation.
go "$SITE/article"
rig_wait '[ "$(st "s[\"tools\"][\"reader\"]")" = False ]' 10 || fail "reader view stayed on"
rig_assert_eq "$(views '[x["scripts"] for x in v if x["role"] == "page"][0]')" True "scripts are on again"
rig_assert_eq "$(ev '' 'document.documentElement.dataset.page')" '"ran"' "scripts run again after reader view"
echo "PASS reader_never_loads_in_the_chrome_context"

# ----- location_asks_then_remembers -------------------------------------------
go "$SITE/where"
rig_wait '[ "$(st "(s[\"tools\"][\"ask\"] or {}).get(\"text\")")" = "http://127.0.0.1:$PORT wants to know your location." ]' 20 ||
  fail "no question: $(st 's["tools"]["ask"]')"
echo "t_browser_tools: navigator.permissions.query says $(ev '' 'document.documentElement.dataset.perm ?? null') while the question is open"
rig_assert_eq "$(st 's["tabs"][0]["title"]')" waiting "nothing was answered before the person"
call '{"call":"browser_permission","args":{"allow":true,"remember":true}}'
rig_wait '[ "$(st "s[\"tools\"][\"ask\"]")" = None ]' 10 || fail "the bar stayed"
rig_assert_eq "$(python3 -I -c 'import sqlite3, sys; print(sqlite3.connect(sys.argv[1]).execute("select origin, kind, allow from permissions").fetchall())' "$SITES")" \
  "[('http://127.0.0.1:$PORT', 'location', 1)]" "remembered for the exact origin"
# The next visit is not asked, and the site sees the answer.
go "$SITE/where"
sleep 2
echo "t_browser_tools: navigator.permissions.query says $(ev '' 'document.documentElement.dataset.perm ?? null') on the next visit"
rig_assert_eq "$(st 's["tools"]["ask"]')" None "a remembered site is not asked again"
[ "$(st 's["tabs"][0]["title"]')" != "error 1" ] || fail "the remembered answer was refused"
# The same server under another name is another site: asked again. Not
# remembered: nothing is kept.
go "http://localhost:$PORT/where"
rig_wait '[ "$(st "(s[\"tools\"][\"ask\"] or {}).get(\"text\")")" = "http://localhost:$PORT wants to know your location." ]' 20 ||
  fail "another origin was not asked: $(st 's["tools"]["ask"]')"
call '{"call":"browser_permission","args":{"allow":false,"remember":false}}'
rig_wait '[ "$(st "s[\"tabs\"][0][\"title\"]")" = "error 1" ]' 10 || fail "the refusal did not reach the site"
rig_assert_eq "$(python3 -I -c 'import sqlite3, sys; print(sqlite3.connect(sys.argv[1]).execute("select count(*) from permissions").fetchone()[0])' "$SITES")" 1 "an answer not ticked is not kept"
echo "PASS location_asks_then_remembers"

echo "ALL BROWSER TOOLS TESTS PASSED"
