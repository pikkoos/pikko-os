#!/usr/bin/env bash
# Session test: the remaining shortcuts (Task 23), through labwc's shipped
# rc.xml (its copy names the binaries just built):
# - Super+M puts the keyboard on the menu bar's Pikko menu (the focused
#   AT-SPI node), Super+D on the dock's first app; Esc gives it back each
#   time (no binding may trap the keyboard).
# - Super+E opens the home folder (file://$HOME) in the default
#   inode/directory app, a test entry that writes a marker, as a service
#   of its own on the apps' socket. Ctrl+Alt+T starts the test terminal
#   (foot.desktop) through `pikko-shellctl open-terminal`, on the apps'
#   socket, as a transient systemd service of its own.
# - `pikko-shellctl close-top-surface` closes the command bar.
# - pikko-shellctl refuses an unknown verb (or none) with exit 2.
# - Super+L (ruling P6): logind's LockedHint goes true on this session
#   first, then swaylock runs (one lock screen); banners are held;
#   agentd (real, watching logind) reports locked and refuses an ask. A
#   second lock request starts nothing more. Unlocking (swaylock exits 0)
#   sets LockedHint false, and banners and agentd come back.
# - Session.Lock from anywhere (logind's Lock signal) and the menu bar's
#   Lock lock the same way.
# - Fail closed: swaylock killed (a crash) leaves LockedHint true and is
#   started again; a swaylock that can't lock (another lock screen holds
#   the screen) leaves LockedHint true.
# - swaylock runs under pikko-lock-stopgap, its child subreaper (the shell
#   never is one): after every unlock, crash and failed lock no zombie is
#   left (no swaylock, no helper, no child of the shell), and the helper is
#   gone. SIGTERM to the helper ends and reaps its lock screen first.
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# shellcheck source-path=SCRIPTDIR
set -euo pipefail
cd "$(dirname "$0")/../../.."
# shellcheck source=../rig/rig.sh
. desktop/docker/rig/rig.sh
# shellcheck source=shell.sh
. desktop/docker/session-tests/shell.sh
trap rig_down EXIT

SCHEMA_DIR="$(mktemp -d /tmp/pikko-schemas.XXXXXX)"
glib-compile-schemas --strict --targetdir="$SCHEMA_DIR" "$PWD/desktop/session/data/schemas"
export GSETTINGS_SCHEMA_DIR="$SCHEMA_DIR"
export GSETTINGS_BACKEND=keyfile

shell_build
cargo build -q --manifest-path desktop/Cargo.toml -p pikko-shell --bin pikko-shellctl
cargo build -q --manifest-path core/Cargo.toml -p agentd
AGENTD_BIN="$PWD/core/target/debug/agentd"
SHELLCTL="$PWD/desktop/target/debug/pikko-shellctl"

# The test's own folders, set before labwc starts: the programs its key
# bindings run (pikko-shellctl open-terminal) read them too.
T="$(mktemp -d /tmp/pikko-t23.XXXXXX)"
export XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/data"
MARKS="$T/marks"
mkdir -p "$XDG_CONFIG_HOME/glib-2.0/settings" "$XDG_DATA_HOME/applications" "$MARKS"

# A marker program: writes its arguments and the socket it was given.
cat >"$T/mark.py" <<'PY'
import os
import sys

with open(sys.argv[1], "w") as f:
    f.write(" ".join(sys.argv[2:]) + "\n")
    f.write("WAYLAND_DISPLAY=" + os.environ.get("WAYLAND_DISPLAY", "") + "\n")
PY
cat >"$XDG_DATA_HOME/applications/org.pikkoos.TestFiles.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Test Files
MimeType=inode/directory;
Exec=python3 $T/mark.py $MARKS/files %u
EOF
cat >"$XDG_CONFIG_HOME/mimeapps.list" <<EOF
[Default Applications]
inode/directory=org.pikkoos.TestFiles.desktop
EOF
# The terminal: a desktop id from pikko-shellctl's fixed list.
cat >"$XDG_DATA_HOME/applications/foot.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Test Terminal
Exec=python3 $T/mark.py $MARKS/terminal
EOF

LABWC_DIR="$(mktemp -d /tmp/pikko-labwc.XXXXXX)"
cp -R "$PWD/desktop/session/data/labwc/." "$LABWC_DIR/"
for b in 'W-m:focus-menu-bar' 'W-d:focus-dock' 'W-e:open-home' 'C-A-t:open-terminal' \
  'Print:screenshot' 'W-l:lock'; do
  grep -q "<keybind key=\"${b%%:*}\"><action name=\"Execute\" command=\"/usr/bin/pikko-shellctl ${b#*:}\" /></keybind>" \
    "$LABWC_DIR/rc.xml" || rig_assert_eq "missing" "${b%%:*}" "the shipped rc.xml binds ${b#*:}"
done
sed -i "s#command=\"/usr/bin/pikko-shellctl #command=\"$SHELLCTL #" "$LABWC_DIR/rc.xml"
# The file-type index real installs keep (dpkg and Flatpak run this): GLib
# 2.88 registers an app's MimeType= types from mimeinfo.cache.
update-desktop-database "$XDG_DATA_HOME/applications"
rig_up --labwc-config "$LABWC_DIR"

# logind (this is the rig's session 3) and systemd's user manager: a
# service for each app, and the apps' socket (a name that isn't the shell's own).
rig_mock_start_file "$PWD/desktop/docker/rig/logind_mock.py" org.freedesktop.login1
LOGIND_CALLS="$RIG_OUT/mock-logind.calls"
rig_mock_systemd
ln -s "$(rig_real_display)" "$RIG_RUNTIME/wayland-1"
# Each app's own service, and the terminal's (Ctrl+Alt+T), runs from the
# mock, as systemd starts it.
rig_mock_systemd_units
gdbus call --session -d org.freedesktop.systemd1 -o /org/freedesktop/systemd1 \
  -m org.freedesktop.DBus.Mock.AddProperty org.freedesktop.systemd1.Manager \
  Environment "<['HOME=$HOME', 'WAYLAND_DISPLAY=wayland-1']>" >/dev/null
# pikko-session-start's note of the apps' socket (for open-terminal).
mkdir -m 700 "$XDG_RUNTIME_DIR/pikko"
echo "WAYLAND_DISPLAY=wayland-1" >"$XDG_RUNTIME_DIR/pikko/apps.env"

# The real agentd, watching logind's LockedHint for this user's session.
rig_spawn env PIKKO_LOCAL_URL=http://127.0.0.1:1/v1 "$AGENTD_BIN" >"$RIG_OUT/agentd.log" 2>&1

PIKKO_TEST_NO_MENUBAR=0 PIKKO_TEST_NO_DOCK=0 shell_start
visible_kinds() { shell_json 'sorted(x["kind"] for x in s["surfaces"] if x["visible"])'; }
rig_wait '[ "$(visible_kinds)" = "['"'"'dock'"'"', '"'"'menu_bar'"'"']" ]' 30 || {
  tail -30 "$RIG_OUT/shell.log" >&2
  rig_assert_eq "$(visible_kinds)" "['dock', 'menu_bar']" "the menu bar and the dock show"
}

# The AT-SPI node that has the keyboard inside pikko-shell, as
# "role:name", or "" when none does.
focused() {
  python3 - <<'PY'
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


def find(acc, inside, depth=0):
    name = acc.get_name() or ""
    inside = inside or (acc.get_role_name() == "application" and "pikko" in name.lower())
    if inside and acc.get_state_set().contains(Atspi.StateType.FOCUSED):
        if acc.get_role_name() not in ("frame", "window", "document web", "scroll pane", "panel", "filler"):
            return f"{acc.get_role_name()}:{name}"
    if depth > 60:
        return None
    for i in range(acc.get_child_count()):
        c = acc.get_child_at_index(i)
        if c is not None:
            hit = find(c, inside, depth + 1)
            if hit:
                return hit
    return None


print(find(Atspi.get_desktop(0), False) or "")
PY
}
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
expect_focus() { # PATTERN TIMEOUT WHAT
  if ! rig_wait "focused | grep -q -- $(printf %q "$1")" "$2"; then
    echo "focused: '$(focused)'" >&2
    shell_names >&2 || true
    rig_assert_eq "$(focused)" "$1" "$3"
  fi
}

# --------------------------------------------- Super+M: the menu bar
rig_key super+m
expect_focus ':Pikko menu$' 15 "Super+M puts the keyboard on the Pikko menu"
# The keyboard really is there: Down opens the menu.
rig_key Down
rig_wait 'shell_names | grep -q "^menu:Pikko menu"' 10 ||
  rig_assert_eq "closed" "open" "Down on the focused Pikko menu opens it"
shell_names | grep -q '^menu item:Lock' || rig_assert_eq "no Lock" "Lock" "the Pikko menu has Lock"
rig_key Escape
rig_wait '! shell_names | grep -q "^menu:Pikko menu"' 10 || rig_assert_eq "open" "closed" "Esc closes the menu"
rig_wait '[ -z "$(focused)" ]' 10 || rig_assert_eq "$(focused)" "" "Esc gives the keyboard back"
# Given back: Down no longer reaches the bar.
rig_key Down
sleep 1
if shell_names | grep -q '^menu:Pikko menu'; then
  rig_assert_eq "open" "closed" "after Esc, keys don't reach the menu bar"
fi
# A second Super+M takes it back as well.
rig_key super+m
expect_focus ':Pikko menu$' 15 "Super+M again"
rig_key super+m
rig_wait '[ -z "$(focused)" ]' 10 || rig_assert_eq "$(focused)" "" "a second Super+M gives it back"

# --------------------------------------------- Super+D: the dock
rig_key super+d
expect_focus 'button:All apps' 15 "Super+D puts the keyboard on the dock (no apps: All apps)"
rig_key Escape
rig_wait '[ -z "$(focused)" ]' 10 || rig_assert_eq "$(focused)" "" "Esc gives the dock's keyboard back"
# Given back: Enter doesn't press All apps.
rig_key Return
sleep 1
bar_visible() { shell_json '[x["visible"] for x in s["surfaces"] if x["kind"] == "command_bar"]'; }
case "$(bar_visible)" in
  *True*) rig_assert_eq "open" "closed" "after Esc, Enter doesn't reach the dock" ;;
esac

# --------------------------------------------- Super+E and Ctrl+Alt+T
rig_key super+e
rig_wait '[ -s "$MARKS/files" ]' 15 || {
  tail -20 "$RIG_OUT/shell.log" >&2
  rig_assert_eq "not started" "started" "Super+E opens the home folder's app"
}
# file://$HOME; GIO hands a local file URI to %u as its path.
case "$(sed -n 1p "$MARKS/files")" in
  "file://$HOME" | "$HOME") ;;
  *) rig_assert_eq "$(sed -n 1p "$MARKS/files")" "file://$HOME" "the home folder" ;;
esac
rig_assert_eq "$(sed -n 2p "$MARKS/files")" "WAYLAND_DISPLAY=wayland-1" "on the apps' socket"
rig_wait 'grep -q "StartTransientUnit \"app-pikko-org.pikkoos.TestFiles-[0-9a-f]\{8\}.service\"" "$RIG_SYSTEMD_CALLS"' 5 ||
  rig_assert_eq "$(grep StartTransientUnit "$RIG_SYSTEMD_CALLS" || true)" "app-pikko-org.pikkoos.TestFiles-….service" \
    "the folder's app gets a service of its own"

rig_key ctrl+alt+t
rig_wait '[ -s "$MARKS/terminal" ]' 15 || rig_assert_eq "not started" "started" "Ctrl+Alt+T starts the terminal"
rig_assert_eq "$(sed -n 2p "$MARKS/terminal")" "WAYLAND_DISPLAY=wayland-1" "the terminal is on the apps' socket"
grep -q 'StartTransientUnit "app-pikko-foot-[0-9a-f]\{8\}.service" "fail"' "$RIG_SYSTEMD_CALLS" ||
  rig_assert_eq "$(grep StartTransientUnit "$RIG_SYSTEMD_CALLS" | tail -1)" "app-pikko-foot-….service" \
    "the terminal runs as a systemd unit of its own"

# --------------------------------------------- pikko-shellctl
rc() { local r=0; "$@" >/dev/null 2>&1 || r=$?; echo "$r"; }
rig_assert_eq "$(rc "$SHELLCTL" reboot)" 2 "an unknown verb is refused"
rig_assert_eq "$(rc "$SHELLCTL" "lock; reboot")" 2 "free-form text is refused"
rig_assert_eq "$(rc "$SHELLCTL")" 2 "no verb is refused"
rig_assert_eq "$(rc "$SHELLCTL" lock extra)" 2 "an extra argument is refused"

rig_key super+space
rig_wait '[ "$(bar_visible)" = "[True]" ]' 20 || rig_assert_eq "$(bar_visible)" "[True]" "the command bar opens"
"$SHELLCTL" close-top-surface
rig_wait '[ "$(bar_visible)" = "[False]" ]' 10 ||
  rig_assert_eq "$(bar_visible)" "[False]" "close-top-surface closes the command bar"

# --------------------------------------------- Super+L (ruling P6)
agentd() { # JSON request -> the reply's JSON
  python3 - "$XDG_RUNTIME_DIR/pikko/agentd.sock" "$1" <<'PY'
import socket
import sys

s = socket.socket(socket.AF_UNIX)
s.settimeout(20)
s.connect(sys.argv[1])
s.sendall(sys.argv[2].encode() + b"\n")
buf = b""
while not buf.endswith(b"\n"):
    chunk = s.recv(65536)
    if not chunk:
        break
    buf += chunk
print(buf.decode().strip())
PY
}
agent_locked() { json_get "$(agentd '{"type":"status"}')" 'j["data"]["locked"]'; }
hint() {
  gdbus call --system -d org.freedesktop.login1 -o /org/freedesktop/login1/session/_3 \
    -m org.freedesktop.DBus.Properties.Get org.freedesktop.login1.Session LockedHint
}
locks() { lock_screens | wc -l; }
# One lock screen, settled: swaylock -f's first process has gone.
one_lock() { [ "$(locks)" = 1 ] && sleep 0.5 && [ "$(locks)" = 1 ]; }
unlock() { kill -USR1 "$(lock_screens)"; } # swaylock's own unlock
held() { shell_json 's["held"]'; }
banners() { shell_json 's["banners"]'; }
# Zombies the lock could leave (as "pid comm"): the shell's own children
# (a helper) and the helpers' children (swaylock's); none is ever left. The
# test's own swaylock below belongs to the container's first process.
zombies() {
  local parents
  parents=" $SHELL_PID $(pgrep -x pikko-lock-stop | tr '\n' ' ')"
  ps -eo stat=,pid=,ppid=,comm= | awk -v parents="$parents" \
    '$1 ~ /^Z/ && index(parents, " " $3 " ") {print $2, $4}'
}
helpers() { pgrep -x pikko-lock-stop | wc -l; }
reaped() { [ -z "$(zombies)" ] && [ "$(helpers)" = 0 ]; }
expect_reaped() { # WHAT
  rig_wait reaped 10 || rig_assert_eq "$(zombies) helpers=$(helpers)" " helpers=0" "$1"
}
hints_set() { grep -c "CALL SetLockedHint /org/freedesktop/login1/session/_3 $1" "$LOGIND_CALLS" || true; }

rig_wait '[ "$(agent_locked)" = False ]' 30 || {
  cat "$RIG_OUT/agentd.log" >&2
  rig_assert_eq "$(agent_locked)" False "agentd reads this session's LockedHint (unlocked)"
}
rig_assert_eq "$(locks)" 0 "no lock screen yet"

rig_key super+l
rig_wait one_lock 15 || {
  tail -20 "$RIG_OUT/shell.log" >&2
  rig_assert_eq "$(locks)" 1 "Super+L runs swaylock"
}
rig_assert_eq "$(hint)" "(<true>,)" "LockedHint is true while swaylock runs"
rig_assert_eq "$(hints_set true)" 1 "SetLockedHint(true) on this session, once"
pid="$(lock_screens)"
rig_assert_eq "$(ps -o comm= -p "$(ps -o ppid= -p "$pid" | tr -d ' ')")" pikko-lock-stop \
  "the lock screen is the helper's child, not the shell's"
rig_assert_eq "$(helpers)" 1 "one helper"
rig_assert_eq "$(tr '\0' ' ' <"/proc/$pid/cmdline")" \
  "/usr/bin/swaylock -f -c 0B1520 --inside-color 0B1520CC --ring-color 9FD3FF --key-hl-color FF8A66 --text-color EAF0F5 --font Inter " \
  "swaylock's fixed command line"
rig_wait '[ "$(agent_locked)" = True ]' 15 || rig_assert_eq "$(agent_locked)" True "agentd's locked mode engages"
reply="$(agentd '{"type":"ask","text":"free up space"}')"
rig_assert_eq "$(json_get "$reply" 'j["type"]')" refused "an ask is refused while locked"
rig_assert_eq "$(json_get "$reply" 'j["data"]["message"]')" "I can do that after you unlock." "in agentd's words"
h0="$(held)"
notify-send -a Mail "While locked" "Hidden"
rig_wait '[ "$(held)" -gt "$h0" ]' 10 || rig_assert_eq "$(held)" "more than $h0" "the lock holds banners"
rig_assert_eq "$(banners)" 0 "no banner while locked"

# Another request while locked (Session.Lock from anywhere, or pikko-shellctl
# lock) starts nothing more.
gdbus call --system -d org.freedesktop.login1 -o /org/freedesktop/login1/session/_3 \
  -m org.freedesktop.login1.Session.Lock >/dev/null
"$SHELLCTL" lock
sleep 1
rig_assert_eq "$(locks)" 1 "one lock screen at a time"

# The user unlocks: swaylock exits 0 (SIGUSR1 is swaylock's own unlock).
unlock
rig_wait '[ "$(locks)" = 0 ] && [ "$(hint)" = "(<false>,)" ]' 15 || {
  tail -20 "$RIG_OUT/shell.log" >&2
  rig_assert_eq "$(locks) $(hint)" "0 (<false>,)" "unlocking clears LockedHint"
}
rig_wait '[ "$(agent_locked)" = False ]' 15 || rig_assert_eq "$(agent_locked)" False "agentd unlocks too"
expect_reaped "after an unlock, everything the lock started is reaped"
rig_wait 'notify-send -a Mail "Unlocked" "Shown" && rig_wait "[ \"\$(banners)\" -ge 1 ]" 1' 10 ||
  rig_assert_eq "$(banners)" "1 or more" "banners show again once unlocked"

# --------------------------------------------- Session.Lock from anywhere
gdbus call --system -d org.freedesktop.login1 -o /org/freedesktop/login1/session/_3 \
  -m org.freedesktop.login1.Session.Lock >/dev/null
rig_wait one_lock 15 || rig_assert_eq "$(locks)" 1 "logind's Lock signal runs swaylock"
rig_assert_eq "$(hint)" "(<true>,)" "LockedHint true"
unlock
rig_wait '[ "$(locks)" = 0 ] && [ "$(hint)" = "(<false>,)" ]' 15 || rig_assert_eq "$(hint)" "(<false>,)" "unlocked"

# --------------------------------------------- the menu bar's Lock
reply="$(shell_call_as menu_bar '{"id":1,"body":{"call":"power_request","args":{"action":"lock"}}}')"
rig_assert_eq "$(json_get "$reply" 'j.get("err")')" None "the menu bar's Lock"
rig_wait one_lock 15 || rig_assert_eq "$(locks)" 1 "the menu bar's Lock runs swaylock"

# --------------------------------------------- fail closed: a crash
falses="$(hints_set false)"
first="$(lock_screens)"
kill -KILL "$first"
rig_wait 'one_lock && [ "$(lock_screens)" != "$first" ]' 15 ||
  rig_assert_eq "$(lock_screens)" "a new one" "a crashed lock screen is started again"
rig_assert_eq "$(hint)" "(<true>,)" "a crash leaves LockedHint true"
rig_assert_eq "$(hints_set false)" "$falses" "nothing set LockedHint false"
rig_assert_eq "$(agent_locked)" True "agentd stays locked"
rig_wait '[ -z "$(zombies)" ]' 10 || rig_assert_eq "$(zombies)" "" "the crashed lock screen is reaped"
unlock
rig_wait '[ "$(locks)" = 0 ] && [ "$(hint)" = "(<false>,)" ]' 15 || rig_assert_eq "$(hint)" "(<false>,)" "unlocked after the relaunch"
expect_reaped "after a crash and a relaunch, everything is reaped"

# --------------------------------------------- fail closed: can't lock
# Another lock screen holds the screen: the shell's swaylock can't lock.
WAYLAND_DISPLAY="$(rig_real_display)" swaylock -f -c 000000
rig_assert_eq "$(locks)" 1 "a lock screen of the test's own"
other="$(lock_screens)"
falses="$(hints_set false)"
trues="$(hints_set true)"
"$SHELLCTL" lock
rig_wait '[ "$(hints_set true)" -gt "$trues" ]' 10 || rig_assert_eq "$(hints_set true)" "more than $trues" "LockedHint true first"
sleep 3
rig_assert_eq "$(lock_screens)" "$other" "the shell's swaylock couldn't lock"
rig_assert_eq "$(hint)" "(<true>,)" "a lock that failed leaves LockedHint true (fail closed)"
rig_assert_eq "$(hints_set false)" "$falses" "nothing set LockedHint false"
expect_reaped "a lock that failed leaves nothing behind"
kill -USR1 "$other"
rig_wait '[ "$(locks)" = 0 ]' 10 || rig_assert_eq "$(locks)" 0 "the test's lock screen goes"
sleep 1
rig_assert_eq "$(hint)" "(<true>,)" "still true: the shell never saw an unlock"
# The next lock and unlock set it right again.
"$SHELLCTL" lock
rig_wait one_lock 15 || rig_assert_eq "$(locks)" 1 "locks again"
unlock
rig_wait '[ "$(locks)" = 0 ] && [ "$(hint)" = "(<false>,)" ]' 15 || rig_assert_eq "$(hint)" "(<false>,)" "unlocked again"
expect_reaped "after the last unlock"

# --------------------------------------------- the helper stopped
# SIGTERM to pikko-lock-stopgap (systemd stopping the shell, or the shell's
# own backstop): it ends swaylock and reaps it before it exits, so no lock
# screen is left behind that the shell no longer follows. The lock screen
# ended without an unlock, so the shell starts it again (fail closed).
"$SHELLCTL" lock
rig_wait one_lock 15 || rig_assert_eq "$(locks)" 1 "locks for the stop check"
helper="$(pgrep -x pikko-lock-stop)"
first="$(lock_screens)"
kill -TERM "$helper"
gone() { ! kill -0 "$1" 2>/dev/null; }
rig_wait 'gone "$first" && gone "$helper"' 10 ||
  rig_assert_eq "$(ps -o stat=,comm= -p "$first" | tr -s ' ' || true)" "" \
    "the stopped helper ended and reaped its lock screen"
rig_wait 'one_lock && [ "$(lock_screens)" != "$first" ]' 15 ||
  rig_assert_eq "$(lock_screens)" "a new one" "the shell starts the lock screen again"
rig_assert_eq "$(hint)" "(<true>,)" "still marked locked"
unlock
rig_wait '[ "$(locks)" = 0 ] && [ "$(hint)" = "(<false>,)" ]' 15 || rig_assert_eq "$(hint)" "(<false>,)" "unlocked after the stop"
expect_reaped "after the helper was stopped"

kill -0 "$SHELL_PID" || rig_assert_eq "exited" "running" "the shell"
