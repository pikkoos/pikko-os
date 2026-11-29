#!/usr/bin/env bash
# Session test: the shell's Wayland worker sees app windows. It has its own
# connection to the compositor's real (trusted) socket and binds
# zwlr_foreign_toplevel_manager_v1. testapp.py opens a window titled
# "Tax <U+202E>gpj.exe" (a right-to-left override); the shell reports it
# (New) with that exact title and app id org.pikkoos.TestApp. Activate moves
# focus to it, maximise and minimise round-trip, and Close closes it (the
# window is gone and the app exits).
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

TESTAPP="$PWD/desktop/docker/rig/testapp.py"
# U+202E RIGHT-TO-LEFT OVERRIDE, as UTF-8 bytes (no locale needed).
TITLE="$(printf 'Tax \xe2\x80\xaegpj.exe')"
# The same title as a Python literal, for expressions over the state.
PY_TITLE='"Tax ‮gpj.exe"'

rig_up
shell_build
shell_start

# toplevel FIELD WHERE: FIELD of the one toplevel matching WHERE (a Python
# expression over `t`), or nothing when there is not exactly one.
toplevel() {
  shell_json '(lambda m: m[0]["'"$1"'"] if len(m) == 1 else "")([t for t in s["toplevels"] if '"$2"'])'
}
window() { # ACTION ID
  shell_test Window "$1" "$2"
}

rig_assert_eq "$(shell_json 's["toplevels"]')" "[]" "no windows before an app starts"

rig_spawn python3 "$TESTAPP" "$TITLE" >"$RIG_OUT/testapp-a.log" 2>&1
# shellcheck disable=SC2034 # read by a rig_wait command below
APP_A="$RIG_LAST_PID"
A_WHERE='t["title"] == '"$PY_TITLE"
if ! rig_wait '[ -n "$(toplevel id "$A_WHERE")" ]' 30; then
  cat "$RIG_OUT/shell.log" "$RIG_OUT/testapp-a.log"
  rig_assert_eq "$(shell_json 's["toplevels"]')" "one window titled $TITLE" "the worker reports the new window"
fi
A="$(toplevel id "$A_WHERE")"
rig_assert_eq "$(toplevel app_id "$A_WHERE")" "org.pikkoos.TestApp" "its app id"
rig_assert_eq "$(shell_json '[t["title"] == '"$PY_TITLE"' for t in s["toplevels"]]')" "[True]" "the exact title, override character and all"
rig_assert_eq "$(toplevel outputs "$A_WHERE")" "['HEADLESS-1']" "it is on HEADLESS-1"
rig_wait '[ "$(toplevel activated "t[\"id\"] == $A")" = True ]' 10 ||
  rig_assert_eq "$(toplevel activated "t[\"id\"] == $A")" True "a new window has focus"

# A second window takes focus; Activate gives it back to the first.
rig_spawn python3 "$TESTAPP" "Second window" >"$RIG_OUT/testapp-b.log" 2>&1
APP_B="$RIG_LAST_PID"
B_WHERE='t["title"] == "Second window"'
rig_wait '[ "$(toplevel activated "$B_WHERE")" = True ]' 30 ||
  rig_assert_eq "$(shell_json 's["toplevels"]')" "the second window focused" "the second window"
B="$(toplevel id "$B_WHERE")"
rig_assert_eq "$(toplevel activated "t[\"id\"] == $A")" False "the first window lost focus"
[ "$A" != "$B" ] || rig_assert_eq "$B" "not $A" "each window has its own id"

window Activate "$A"
rig_wait '[ "$(toplevel activated "t[\"id\"] == $A")" = True ]' 10 ||
  rig_assert_eq "$(toplevel activated "t[\"id\"] == $A")" True "Activate focuses the first window"
rig_assert_eq "$(toplevel activated "t[\"id\"] == $B")" False "and the second one loses focus"

window Maximise "$A"
rig_wait '[ "$(toplevel maximised "t[\"id\"] == $A")" = True ]' 10 ||
  rig_assert_eq "$(toplevel maximised "t[\"id\"] == $A")" True "Maximise"
window Unmaximise "$A"
rig_wait '[ "$(toplevel maximised "t[\"id\"] == $A")" = False ]' 10 ||
  rig_assert_eq "$(toplevel maximised "t[\"id\"] == $A")" False "Unmaximise"

window Minimise "$B"
rig_wait '[ "$(toplevel minimised "t[\"id\"] == $B")" = True ]' 10 ||
  rig_assert_eq "$(toplevel minimised "t[\"id\"] == $B")" True "Minimise"
window Unminimise "$B"
rig_wait '[ "$(toplevel minimised "t[\"id\"] == $B")" = False ]' 10 ||
  rig_assert_eq "$(toplevel minimised "t[\"id\"] == $B")" False "Unminimise"

# Close: the window is gone and the app has exited.
window Close "$A"
rig_wait '[ -z "$(toplevel id "t[\"id\"] == $A")" ]' 10 ||
  rig_assert_eq "$(shell_json 's["toplevels"]')" "no window $A" "Close removes the window"
rig_wait '! kill -0 "$APP_A"' 10 || rig_assert_eq "running" "exited" "the closed app ends"
rig_assert_eq "$(shell_json '[t["id"] for t in s["toplevels"]]')" "[$B]" "the other window stays"

# A command for a window that is gone, or an unknown action, changes nothing.
window Close "$A"
if window Explode "$B" 2>/dev/null; then
  rig_assert_eq "accepted" "refused" "an unknown window action"
fi
sleep 0.5
kill -0 "$APP_B" || rig_assert_eq "exited" "running" "the second app is untouched"
rig_assert_eq "$(shell_json '[t["id"] for t in s["toplevels"]]')" "[$B]" "still one window"
kill -0 "$SHELL_PID" || rig_assert_eq "exited" "running" "the shell"
