#!/usr/bin/env bash
# Session test: the safe desktop (Task 30, design 9.5.6), against the
# session-bus systemd mock, logind's mock and labwc with the shipped menus.
# - The units: pikko-shell.service gives up after 3 starts in 60 s and then
#   starts pikko-safe.service (OnFailure=); pikko-safe restarts itself on
#   failure, within a limit of its own, and starts nothing when it fails.
# - pikko-safe is native GTK: it never links WebKit.
# - The card shows the exact words (AT-SPI) and exactly three buttons: Try
#   again, Open Terminal, Log out ("Go back to the Ubuntu desktop" is for
#   converted machines, not SP1). It takes the keyboard: Try again has the
#   focus, Tab moves through the three buttons and wraps, Shift+Tab goes
#   back, and Esc does nothing (the card stays; nothing is called).
# - Log out (keyboard) records logind TerminateSession("3"), once.
# - Open Terminal (keyboard) starts the first installed terminal of the
#   fixed list on the apps' socket, in an app scope of its own, and the
#   card stays.
# - Try again (Enter, on a fresh card) records ResetFailedUnit
#   ("pikko-shell.service") and then StartUnit("pikko-shell.service",
#   "replace"), nothing else, and the card exits 0; the terminal it started
#   keeps running. It works with no agentd and opens no network socket.
# - labwc's root menu (ruling P31): with no shell running, Log out ends the
#   session through logind at once (there is no question to ask); with the
#   shell running, it asks "Log out now?" and logs nobody out.
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# shellcheck source-path=SCRIPTDIR
set -euo pipefail
cd "$(dirname "$0")/../../.."
# shellcheck source=../rig/rig.sh
. desktop/docker/rig/rig.sh
# shellcheck source=shell.sh
. desktop/docker/session-tests/shell.sh
trap 'rig_down; pkill -f "sleep 600.35" 2>/dev/null || true' EXIT

D="$PWD/desktop/session/data"
COPY="Pikko's desktop keeps stopping. Your apps and files are safe."

# ------------------------------------------------------------- the units
key() { # FILE KEY: every value of KEY
  sed -n "s/^$2=//p" "$1"
}
S="$D/units/pikko-shell.service"
F="$D/units/pikko-safe.service"
rig_assert_eq "$(key "$S" StartLimitBurst)" 3 "the shell: 3 starts"
rig_assert_eq "$(key "$S" StartLimitIntervalSec)" 60 "the shell: in 60 s"
rig_assert_eq "$(key "$S" Restart)" on-failure "the shell restarts on failure"
rig_assert_eq "$(key "$S" OnFailure)" pikko-safe.service "the shell's failure starts the safe desktop"
[ -f "$F" ] || rig_assert_eq "missing" "$F" "the safe desktop's unit"
rig_assert_eq "$(key "$F" ExecStart)" /usr/libexec/pikko/pikko-safe "pikko-safe's fixed path"
rig_assert_eq "$(key "$F" EnvironmentFile)" "%t/pikko/trusted.env" "pikko-safe draws on the real socket (layer shell)"
rig_assert_eq "$(key "$F" PartOf)" graphical-session.target "pikko-safe ends with the session"
rig_assert_eq "$(key "$F" Restart)" on-failure "pikko-safe restarts on failure"
rig_assert_eq "$(key "$F" StartLimitBurst)" 3 "pikko-safe: a limit of its own"
rig_assert_eq "$(key "$F" StartLimitIntervalSec)" 60 "pikko-safe: in 60 s"
rig_assert_eq "$(key "$F" OnFailure)" "" "pikko-safe's own failure starts nothing (the root menu remains)"
# The root menu still offers Terminal and Log out (Task 14).
for item in '<item label="Terminal"><action name="Execute" command="/usr/bin/pikko-shellctl open-terminal" /></item>' \
  '<item label="Log out"><action name="Execute" command="/usr/bin/pikko-shellctl log-out" /></item>'; do
  grep -qF "$item" "$D/labwc/menu.xml" || rig_assert_eq "missing" "$item" "the root menu"
done

# ------------------------------------------------------------ the builds
shell_ui_ready
cargo build -q --manifest-path desktop/Cargo.toml -p pikko-shell --bin pikko-shellctl --bin pikko-safe
SHELLCTL="$PWD/desktop/target/debug/pikko-shellctl"
SAFE_BIN="$PWD/desktop/target/debug/pikko-safe"
libs="$(readelf -d "$SAFE_BIN")"
grep -q 'libwebkitgtk' <<<"$libs" && rig_assert_eq "links WebKit" "no WebKit" "pikko-safe's libraries"
grep -q 'libgtk-4' <<<"$libs" || rig_assert_eq "no GTK" "GTK 4" "pikko-safe is a native GTK card"

LABWC_DIR="$(mktemp -d /tmp/pikko-labwc.XXXXXX)"
cp -R "$D/labwc/." "$LABWC_DIR/"
sed -i "s#command=\"/usr/bin/pikko-shellctl #command=\"$SHELLCTL #" "$LABWC_DIR/rc.xml" "$LABWC_DIR/menu.xml"
# labwc starts before the private system bus (logind's mock) exists, so
# its children (the root menu's pikko-shellctl) find that bus through a
# fixed path, linked to it once it runs.
printf '\nDBUS_SYSTEM_BUS_ADDRESS=unix:path=%s/system_bus\n' "$LABWC_DIR" >>"$LABWC_DIR/environment"
XDG_DATA_HOME="$(mktemp -d /tmp/pikko-data.XXXXXX)"
export XDG_DATA_HOME
mkdir -p "$XDG_DATA_HOME/applications"
# A stand-in terminal (the rig has none installed): a process we can find.
cat >"$XDG_DATA_HOME/applications/foot.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Test terminal
Exec=sleep 600.35
DESKTOP
export GIO_USE_VFS=local

rig_up --labwc-config "$LABWC_DIR"
rig_mock_systemd
# The terminal's own scope (as the dock's apps get).
gdbus call --session -d org.freedesktop.systemd1 -o /org/freedesktop/systemd1 \
  -m org.freedesktop.DBus.Mock.AddMethod org.freedesktop.systemd1.Manager \
  StartTransientUnit 'ssa(sv)a(sa(sv))' o 'ret = "/org/freedesktop/systemd1/job/2"' >/dev/null
rig_mock_start_file "$PWD/desktop/docker/rig/logind_mock.py" org.freedesktop.login1
CALLS="$RIG_OUT/mock-logind.calls"
ln -s "$RIG_RUNTIME/system_bus" "$LABWC_DIR/system_bus"
mkdir -p "$RIG_RUNTIME/pikko"
echo "WAYLAND_DISPLAY=wayland-7" >"$RIG_RUNTIME/pikko/apps.env"
# No agentd: its socket isn't there (the card never needs it).
[ ! -e "$RIG_RUNTIME/pikko/agentd.sock" ] || rig_assert_eq "agentd" "none" "no assistant in this test"

# Every accessible in pikko-safe as "role:name", "*" after the focused one.
safe_tree() {
  python3 - <<'PY'
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


def walk(n, depth):
    focused = n.get_state_set().contains(Atspi.StateType.FOCUSED)
    yield f"{n.get_role_name()}:{n.get_name() or ''}{'*' if focused else ''}"
    if depth < 32:
        for i in range(n.get_child_count()):
            c = n.get_child_at_index(i)
            if c is not None:
                yield from walk(c, depth + 1)


desk = Atspi.get_desktop(0)
for i in range(desk.get_child_count()):
    app = desk.get_child_at_index(i)
    if app is not None and app.get_name() == "pikko-safe":
        print("\n".join(walk(app, 0)))
PY
}
buttons() { safe_tree | sed -n 's/^push button:\(.*\)$/\1/p; s/^button:\(.*\)$/\1/p' | tr -d '*'; }
focused() { safe_tree | sed -n 's/^.*:\(.*\)\*$/\1/p'; }
focus_is() { # NAME WHAT
  rig_wait "[ \"\$(focused)\" = $(printf %q "$1") ]" 10 || rig_assert_eq "$(focused)" "$1" "$2"
}
safe_start() {
  rig_spawn "$SAFE_BIN"
  SAFE="$RIG_LAST_PID"
  rig_wait 'safe_tree | grep -qxF -- "label:$COPY"' 30 || {
    safe_tree >&2 || true
    rig_assert_eq "missing" "$COPY" "the card's words"
  }
  sleep 1 # its buttons arm
}
systemd_calls() { grep -cE 'ResetFailedUnit|StartUnit|StopUnit|RestartUnit' "$RIG_SYSTEMD_CALLS" || true; }
terminates() { grep -c 'CALL TerminateSession ' "$CALLS" || true; }

# -------------------------------------------------------------- the card
safe_start
rig_assert_eq "$(buttons | tr '\n' '|')" "Try again|Open Terminal|Log out|" "exactly the three buttons, in order"
safe_tree | grep -qi 'ubuntu' && rig_assert_eq "offered" "hidden" "no Ubuntu desktop in SP1"
# It opens no network socket and needs no agentd.
rig_assert_eq "$(proc_tcp_sockets "$SAFE")" "" "pikko-safe opens no TCP socket"

# ---------------------------------------------------------- the keyboard
focus_is "Try again" "the card takes the keyboard, Try again focused"
rig_key Tab
focus_is "Open Terminal" "Tab moves to Open Terminal"
rig_key Tab
focus_is "Log out" "Tab moves to Log out"
rig_key Tab
focus_is "Try again" "Tab wraps to Try again"
rig_key Escape
sleep 1
kill -0 "$SAFE" 2>/dev/null || rig_assert_eq "gone" "shown" "Esc keeps the card"
safe_tree | grep -qxF -- "label:$COPY" || rig_assert_eq "missing" "$COPY" "the card after Esc"
rig_assert_eq "$(systemd_calls)" 0 "Esc calls nothing (systemd)"
rig_assert_eq "$(terminates)" 0 "Esc calls nothing (logind)"
focus_is "Try again" "Esc leaves the focus where it was"

# -------------------------------------------------------------- Log out
# A real keyboard's Shift+Tab is ISO_Left_Tab with Shift (wtype's own
# keymap would send plain Tab, which GTK doesn't bind with Shift).
rig_key shift+ISO_Left_Tab
focus_is "Log out" "Shift+Tab goes back (wrapping) to Log out"
rig_key Return
rig_wait '[ "$(terminates)" = 1 ]' 10 || rig_assert_eq "$(terminates)" 1 "Log out ends the session"
grep -q 'CALL TerminateSession /org/freedesktop/login1 3$' "$CALLS" ||
  rig_assert_eq "$(grep 'CALL TerminateSession' "$CALLS")" "TerminateSession 3" "this session, by \$XDG_SESSION_ID"
rig_assert_eq "$(systemd_calls)" 0 "Log out starts nothing"

# --------------------------------------------------------- Open Terminal
rig_key shift+ISO_Left_Tab
focus_is "Open Terminal" "Shift+Tab to Open Terminal"
rig_key Return
rig_wait 'pgrep -f "sleep 600.35"' 15 || { cat "$RIG_OUT/safe.log" >&2 || true; rig_assert_eq "none" "a terminal" "Open Terminal"; }
TPID="$(pgrep -f 'sleep 600.35' | head -n 1)"
tenv="$(tr '\0' '\n' <"/proc/$TPID/environ")"
grep -qxF 'WAYLAND_DISPLAY=wayland-7' <<<"$tenv" ||
  rig_assert_eq "$(grep '^WAYLAND_DISPLAY=' <<<"$tenv")" "WAYLAND_DISPLAY=wayland-7" "the terminal gets the apps' socket"
grep -qF "$(basename "$(rig_real_display)")" <<<"$tenv" && rig_assert_eq "the real socket" "the apps' one" "the terminal's environment"
rig_wait 'grep -q "StartTransientUnit \"app-pikko-foot-[0-9a-f]\{8\}.scope\" \"fail\"" "$RIG_SYSTEMD_CALLS"' 10 ||
  { cat "$RIG_SYSTEMD_CALLS" >&2; rig_assert_eq "no scope" "app-pikko-foot-*.scope" "the terminal gets a scope of its own"; }
sleep 1
kill -0 "$SAFE" 2>/dev/null || rig_assert_eq "gone" "shown" "the card stays after Open Terminal"
rig_assert_eq "$(systemd_calls)" 0 "Open Terminal starts no unit"

# ------------------------------------------------------------- Try again
kill "$SAFE"
wait "$SAFE" 2>/dev/null || true
safe_start
focus_is "Try again" "a fresh card: Try again focused"
rig_key Return
rc=0
for _ in $(seq 1 100); do
  kill -0 "$SAFE" 2>/dev/null || break
  sleep 0.1
done
wait "$SAFE" || rc=$?
rig_assert_eq "$rc" 0 "Try again: the card exits 0"
rig_assert_eq "$(grep -cE 'ResetFailedUnit|StartUnit' "$RIG_SYSTEMD_CALLS")" 2 "exactly two calls"
first="$(grep -nE 'ResetFailedUnit|StartUnit' "$RIG_SYSTEMD_CALLS" | head -1)"
second="$(grep -nE 'ResetFailedUnit|StartUnit' "$RIG_SYSTEMD_CALLS" | tail -1)"
[[ "$first" == *'ResetFailedUnit "pikko-shell.service"' ]] ||
  rig_assert_eq "$first" 'ResetFailedUnit "pikko-shell.service"' "first, the failed state goes"
[[ "$second" == *'StartUnit "pikko-shell.service" "replace"' ]] ||
  rig_assert_eq "$second" 'StartUnit "pikko-shell.service" "replace"' "then the shell starts"
rig_assert_eq "$(terminates)" 1 "Try again logs nobody out"
pgrep -f 'sleep 600.35' >/dev/null || rig_assert_eq "gone" "running" "the terminal outlives the card"

# ---------------------------------------- the root menu, with no shell
rig_bus_has session "$SHELL_BUS_NAME" && rig_assert_eq "running" "stopped" "no shell yet"
sleep 1
rig_key super+F10 # W-F10: ShowMenu root-menu (labwc-test/rc.xml)
sleep 1
rig_key Down
rig_key Down
rig_key Return
rig_wait '[ "$(terminates)" = 2 ]' 10 || {
  tail -20 "$RIG_OUT/labwc.log" >&2
  rig_assert_eq "$(terminates)" 2 "no shell: the root menu's Log out ends the session"
}
grep 'CALL TerminateSession' "$CALLS" | tail -1 | grep -q ' 3$' ||
  rig_assert_eq "$(grep 'CALL TerminateSession' "$CALLS" | tail -1)" "… 3" "this session"

# ---------------------------------- the root menu, with the shell running
shell_build
shell_start
rig_key super+F10
sleep 1
rig_key Down
rig_key Down
rig_key Return
rig_wait '[[ "$(shell_json "sorted(x[\"kind\"] for x in s[\"surfaces\"] if x[\"visible\"])")" == *power_dialog* ]]' 20 ||
  rig_assert_eq "$(shell_json 's["surfaces"]')" "power_dialog" "the shell asks first"
sleep 2
rig_assert_eq "$(terminates)" 2 "the shell running: nobody is logged out without the answer"
rig_key Escape
echo "t_safe: OK"
