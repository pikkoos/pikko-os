#!/usr/bin/env bash
# Session test: Shut down, Restart and Log out (Task 29, design 9.5.3), the
# restart toast (9.5.2) and "Pikko was updated", against logind's mock
# (with inhibitors held) and labwc with the shipped menus.
# - Shut down with an app that refuses to close (testapp.py
#   --refuse-close) open: the app is asked to close; nothing shows for 10
#   seconds; then the shut-down dialog lists "TestApp" and "Firefox is
#   downloading" (a blocking shutdown inhibitor; a sleep-only one isn't
#   listed). Nothing is powered off until "Shut down anyway" is clicked;
#   then logind gets exactly one PowerOff(true).
# - labwc's root menu's Log out (right-click on the desktop; W-F10 in the
#   rig) runs `pikko-shellctl log-out`: the same flow, so the dialog says
#   "Log out anyway". Esc (the dialog clicked first: it never takes the
#   keyboard by itself) cancels: no TerminateSession.
# - /run/reboot-required appearing (a test path: the rig's user can't
#   write /run) shows the restart toast: "Restart to finish updating", Now
#   and Remind me, no Tonight. Remind me hides it.
# - The shell's binary replaced on disk (as an upgrade does): "Pikko was
#   updated" shows once, and the shell keeps running (same PID).
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# shellcheck source-path=SCRIPTDIR
set -euo pipefail
cd "$(dirname "$0")/../../.."
# shellcheck source=../rig/rig.sh
. desktop/docker/rig/rig.sh
# shellcheck source=shell.sh
. desktop/docker/session-tests/shell.sh
trap 'rig_down; kill ${APP:-} ${INH:-} 2>/dev/null || true' EXIT

D="$PWD/desktop/session/data"
TESTAPP="$PWD/desktop/docker/rig/testapp.py"

shell_build
cargo build -q --manifest-path desktop/Cargo.toml -p pikko-shell --bin pikko-shellctl
cargo build -q --manifest-path desktop/Cargo.toml -p rig-probe --bin rig-click
SHELLCTL="$PWD/desktop/target/debug/pikko-shellctl"
CLICK="$PWD/desktop/target/debug/rig-click"

# labwc with the shipped menus; their pikko-shellctl is the one just built.
grep -q '<item label="Log out"><action name="Execute" command="/usr/bin/pikko-shellctl log-out" /></item>' "$D/labwc/menu.xml" ||
  rig_assert_eq "missing" "pikko-shellctl log-out" "the root menu's Log out is the shell's"
LABWC_DIR="$(mktemp -d /tmp/pikko-labwc.XXXXXX)"
cp -R "$D/labwc/." "$LABWC_DIR/"
sed -i "s#command=\"/usr/bin/pikko-shellctl #command=\"$SHELLCTL #" "$LABWC_DIR/rc.xml" "$LABWC_DIR/menu.xml"

rig_up --labwc-config "$LABWC_DIR"
rig_mock_start_file "$PWD/desktop/docker/rig/logind_mock.py" org.freedesktop.login1
CALLS="$RIG_OUT/mock-logind.calls"

# Two inhibitors, held for the whole test: a download blocking shut down
# (and sleep), and music blocking sleep only.
cat >"$RIG_RUNTIME/inhibit.py" <<'PY'
import time

import dbus

bus = dbus.SystemBus()
m = dbus.Interface(bus.get_object("org.freedesktop.login1", "/org/freedesktop/login1"),
                   "org.freedesktop.login1.Manager")
held = [m.Inhibit("shutdown:sleep", "Firefox", "downloading", "block"),
        m.Inhibit("sleep", "Music", "playing", "block")]
print("held", flush=True)
time.sleep(1200)
PY
python3 "$RIG_RUNTIME/inhibit.py" >"$RIG_OUT/inhibit.log" 2>&1 &
INH=$!
rig_wait 'grep -q held "$RIG_OUT/inhibit.log"' 10 || rig_assert_eq "none" "held" "the inhibitors"

# The shell runs from a copy of its binary, so the test can replace it.
mkdir -p "$RIG_RUNTIME/bin"
cp "$SHELL_BIN" "$RIG_RUNTIME/bin/pikko-shell"
SHELL_BIN="$RIG_RUNTIME/bin/pikko-shell"
export PIKKO_TEST_REBOOT_REQUIRED="$RIG_RUNTIME/reboot-required"
shell_start
FIRST_PID="$SHELL_PID"

kinds() { shell_json 'sorted(x["kind"] for x in s["surfaces"] if x["visible"])'; }
has_kind() { [[ "$(kinds)" == *"'$1'"* ]]; }
shell_names() {
  rig_atspi_dump | python3 -c '
import json, sys

def walk(n, inside):
    inside = inside or (n["role"] == "application" and "pikko" in n["name"].lower())
    if inside and n["name"]:
        yield n["role"] + ":" + n["name"]
    for c in n.get("children", []):
        yield from walk(c, inside)

print("\n".join(walk(json.load(sys.stdin), False)))'
}
calls_of() { grep -c "CALL $1 " "$CALLS" || true; }
windows() { shell_json 'len(s["toplevels"])'; }
notes() { shell_json 's["notifications"]'; }
# The coral button on screen (the dialog's going-ahead one): "x y left top".
coral_button() {
  rig_shot coral
  python3 - "$RIG_OUT/coral.png" <<'PY'
import sys
from PIL import Image

im = Image.open(sys.argv[1]).convert("RGB")
w, h = im.size
pts = [(x, y) for x in range(0, w, 2) for y in range(0, h, 2) if im.getpixel((x, y)) == (0xFF, 0x8A, 0x66)]
if len(pts) < 50:
    sys.exit(1)
xs, ys = [p[0] for p in pts], [p[1] for p in pts]
print((min(xs) + max(xs)) // 2, (min(ys) + max(ys)) // 2, min(xs), min(ys))
PY
}

# ------------------------------------------------------ Shut down
python3 "$TESTAPP" --refuse-close "Unsaved work" >"$RIG_OUT/testapp.log" 2>&1 &
APP=$!
rig_wait '[ "$(windows)" = 1 ]' 20 || rig_assert_eq "$(windows)" 1 "the test app's window"
start="$(rig_uptime)"
reply="$(shell_call_as menu_bar '{"id":1,"body":{"call":"power_request","args":{"action":"shut_down"}}}')"
rig_assert_eq "$(json_get "$reply" 'j["err"]')" None "Shut down is accepted"
sleep 6
has_kind power_dialog && rig_assert_eq "shown" "not yet" "no dialog before 10 seconds"
kill -0 "$APP" || rig_assert_eq "closed" "open" "the test app refused to close"
rig_assert_eq "$(calls_of PowerOff)" 0 "nothing powered off while apps are asked"
rig_wait 'has_kind power_dialog' 15 || {
  tail -30 "$RIG_OUT/shell.log" >&2
  rig_assert_eq "$(kinds)" "power_dialog" "the dialog after 10 seconds"
}
shown=$(($(rig_uptime) - start))
[ "$shown" -ge 9 ] || rig_assert_eq "$shown" ">= 9" "seconds before the dialog"
rig_wait 'shell_names | grep -q "Firefox is downloading"' 15 || {
  shell_names >&2 || true
  rig_assert_eq "missing" "Firefox is downloading" "the busy line"
}
names="$(shell_names)"
grep -q ':These apps are still open$' <<<"$names" || rig_assert_eq "missing" "These apps are still open" "the dialog's title"
grep -q ':TestApp$' <<<"$names" || rig_assert_eq "missing" "TestApp" "the app still open"
grep -q 'Music is playing' <<<"$names" && rig_assert_eq "listed" "not listed" "a sleep-only inhibitor"
grep -q 'button:Shut down anyway$' <<<"$names" || rig_assert_eq "missing" "Shut down anyway" "the button"
grep -q 'button:Cancel$' <<<"$names" || rig_assert_eq "missing" "Cancel" "the button"
rig_assert_eq "$(calls_of PowerOff)" 0 "nothing powered off before the click"
# The menu bar can't answer it; only the dialog can.
reply="$(shell_call_as menu_bar '{"id":2,"body":{"call":"power_confirm"}}')"
rig_assert_eq "$(json_get "$reply" 'j["err"]')" "That's answered in the shut-down dialog." "the menu bar can't confirm"
sleep 1 # the button arms
read -r bx by _ _ < <(coral_button) || rig_assert_eq "none" "a coral button" "Shut down anyway on screen"
"$CLICK" "$bx" "$by"
rig_wait 'grep -q "CALL PowerOff /org/freedesktop/login1 true$" "$CALLS"' 10 ||
  rig_assert_eq "$(grep 'CALL PowerOff' "$CALLS" || true)" "CALL PowerOff … true" "Shut down anyway"
sleep 1
rig_assert_eq "$(calls_of PowerOff)" 1 "exactly one PowerOff(true)"
rig_assert_eq "$(calls_of Reboot)" 0 "no Reboot"
rig_wait '! has_kind power_dialog' 10 || rig_assert_eq "$(kinds)" "no power_dialog" "the dialog goes"

# ------------------------------------------- the root menu's Log out
sleep 1
rig_key super+F10 # W-F10: ShowMenu root-menu (labwc-test/rc.xml)
sleep 1
rig_key Down
rig_key Down
rig_key Return
rig_wait 'has_kind power_dialog' 20 || {
  tail -30 "$RIG_OUT/shell.log" >&2
  rig_assert_eq "$(kinds)" "power_dialog" "the root menu's Log out leads to Pikko's dialog"
}
rig_wait 'shell_names | grep -q "button:Log out anyway$"' 15 || {
  shell_names >&2 || true
  rig_assert_eq "missing" "Log out anyway" "the Log out dialog"
}
shell_names | grep -q 'Firefox is downloading' && rig_assert_eq "listed" "not listed" "inhibitors don't hold up Log out"
rig_assert_eq "$(calls_of TerminateSession)" 0 "not logged out without asking"
# The dialog never took the keyboard: a click on it (above its buttons)
# gives it the keyboard, then Esc is Cancel.
sleep 1
read -r _ _ left top < <(coral_button) || rig_assert_eq "none" "a coral button" "Log out anyway on screen"
"$CLICK" $((left - 50)) $((top - 25))
sleep 0.5
rig_key Escape
rig_wait '! has_kind power_dialog' 10 || rig_assert_eq "$(kinds)" "no power_dialog" "Esc cancels"
sleep 1
rig_assert_eq "$(calls_of TerminateSession)" 0 "Cancel: no TerminateSession"
kill -0 "$APP" || rig_assert_eq "closed" "open" "the test app is still open"

# ---------------------------------------------- the restart toast
has_kind restart_toast && rig_assert_eq "shown" "not yet" "no toast without a restart needed"
touch "$PIKKO_TEST_REBOOT_REQUIRED"
rig_wait 'has_kind restart_toast' 15 || rig_assert_eq "$(kinds)" "restart_toast" "the restart toast"
rig_wait 'shell_names | grep -q "Restart to finish updating"' 15 ||
  rig_assert_eq "missing" "Restart to finish updating" "the toast's words"
names="$(shell_names)"
grep -q 'button:Now$' <<<"$names" || rig_assert_eq "missing" "Now" "the toast's button"
grep -q 'button:Remind me$' <<<"$names" || rig_assert_eq "missing" "Remind me" "the toast's button"
grep -qi 'tonight' <<<"$names" && rig_assert_eq "Tonight" "none" "no Tonight yet"
reply="$(shell_call_as dialog '{"id":3,"body":{"call":"power_restart_toast","args":{"choice":"remind_me"}}}')"
rig_assert_eq "$(json_get "$reply" 'j["err"]')" None "Remind me"
rig_wait '! has_kind restart_toast' 10 || rig_assert_eq "$(kinds)" "no restart_toast" "Remind me hides it"
rig_assert_eq "$(calls_of Reboot)" 0 "the toast restarts nothing by itself"

# ------------------------------------------------ Pikko was updated
before="$(notes)"
cp "$SHELL_BIN" "$SHELL_BIN.new"
mv -f "$SHELL_BIN.new" "$SHELL_BIN"
rig_wait '[ "$(notes)" = $((before + 1)) ]' 15 || rig_assert_eq "$(notes)" $((before + 1)) "one notification"
rig_wait 'shell_names | grep -q "Pikko was updated"' 15 || {
  shell_names >&2 || true
  rig_assert_eq "missing" "Pikko was updated" "the updated banner"
}
# (Its body, "Log out and in to finish.", is plain text with no accessible
# name of its own: shell-core's power tests pin the words.)
# Once: another upgrade says nothing more.
cp "$SHELL_BIN" "$SHELL_BIN.new"
mv -f "$SHELL_BIN.new" "$SHELL_BIN"
sleep 3
rig_assert_eq "$(notes)" $((before + 1)) "said once"
rig_assert_eq "$SHELL_PID" "$FIRST_PID" "the same shell"
kill -0 "$SHELL_PID" || rig_assert_eq "exited" "running" "the shell never restarts itself"
grep -q ' (deleted)$' < <(readlink "/proc/$SHELL_PID/exe") || rig_assert_eq "$(readlink "/proc/$SHELL_PID/exe")" "… (deleted)" "it runs the replaced binary"
echo "t_power: OK"
