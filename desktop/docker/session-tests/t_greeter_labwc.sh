#!/usr/bin/env bash
# Session test: the greeter's own labwc (SP3 Task 15). labwc starts the way
# greetd.toml starts it, `labwc -C desktop/greeter/data/labwc -S pikko-greeter`,
# over the fake greetd, so the config in the package is what is tested:
# the greeter covers every output, labwc ends when the greeter ends, the
# right-click menu is empty and no key binding lets a person out.
#   desktop/docker/rig-run.sh desktop/docker/session-tests/run.sh t_greeter_labwc
# Needs the prebuilt UI (desktop/docker/ui-run.sh npm run build).
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# shellcheck source-path=SCRIPTDIR
set -uo pipefail
cd "$(dirname "$0")/../../.." || exit 2
# shellcheck source=../rig/rig.sh
. desktop/docker/rig/rig.sh
# shellcheck source=shell.sh
. desktop/docker/session-tests/shell.sh
# shellcheck source=lock.sh
. desktop/docker/session-tests/lock.sh
cleanup() {
  rig_down
}
trap cleanup EXIT

shell_ui_ready || exit 1
cargo build -q --manifest-path desktop/Cargo.toml -p pikko-greeter --features test-hooks || exit 1
cargo build -q --manifest-path desktop/Cargo.toml -p pikko-auth --features fake --bin greetd_fake || exit 1
BIN="$PWD/desktop/target/debug"
GREETER_DATA="$PWD/desktop/greeter/data"
GREETD_LOG=""

# rig_up, but labwc is the greeter's own: $1 is the labwc config folder, $2 the
# number of outputs. The greeter is labwc's -S command, as in greetd.toml.
greeter_labwc_up() {
  local config="$1" outputs="$2"
  set -a
  # shellcheck source=/dev/null # plain VAR=value lines
  . "$RIG_DIR/rig.env"
  set +a
  export WLR_HEADLESS_OUTPUTS="$outputs" GDK_BACKEND=wayland
  unset DISPLAY WAYLAND_DISPLAY
  mkdir -p "$RIG_OUT"
  RIG_RUNTIME="$(mktemp -d /tmp/rig-runtime.XXXXXX)"
  chmod 700 "$RIG_RUNTIME"
  export XDG_RUNTIME_DIR="$RIG_RUNTIME" XDG_SESSION_ID=3 XDG_STATE_HOME="$RIG_RUNTIME/state"
  mkdir -p "$XDG_STATE_HOME" "$RIG_RUNTIME/gruns" "$RIG_RUNTIME/gstate"
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$RIG_RUNTIME/bus"
  rig_spawn dbus-daemon --session --nofork --nopidfile --address="$DBUS_SESSION_BUS_ADDRESS"
  rig_wait '[ -S "$RIG_RUNTIME/bus" ]' 10 || { echo "no session bus" >&2; exit 1; }
  rig_mock_start_file desktop/docker/rig/logind_mock.py org.freedesktop.login1 || exit 1
  GREETD_SOCK="$RIG_RUNTIME/greetd.sock"
  GREETD_LOG="$RIG_OUT/greetd-labwc-$$.log"
  : >"$GREETD_LOG"
  export GREETD_SOCK
  GREETD_FAKE_LOG="$GREETD_LOG" rig_spawn "$BIN/greetd_fake" >"$RIG_OUT/greetd-fake.out" 2>&1
  rig_wait 'grep -qx READY "$GREETD_LOG"' 10 || { echo "no fake greetd" >&2; exit 1; }
  lock_passphrase
  export PIKKO_GREETER_RUN_DIR="$RIG_RUNTIME/gruns" PIKKO_GREETER_STATE_DIR="$RIG_RUNTIME/gstate"
  rig_spawn labwc -C "$config" -S "$BIN/pikko-greeter" >"$RIG_OUT/labwc.log" 2>&1
  RIG_LABWC_PID="$RIG_LAST_PID"
  rig_wait '[ -S "$RIG_RUNTIME/wayland-0" ] && WAYLAND_DISPLAY=wayland-0 wlr-randr' 15 || {
    cat "$RIG_OUT/labwc.log" >&2
    exit 1
  }
  export WAYLAND_DISPLAY=wayland-0
  rig_spawn wtype -s 3000000
  sleep 0.2
  rig_output_place
}

gt_json() { # EXPR over the greeter's State() as `s`
  python3 - "$1" <<'PY'
import json
import sys

import dbus

bus = dbus.SessionBus()
o = bus.get_object("org.pikkoos.Greeter", "/org/pikkoos/GreeterTest1")
s = json.loads(dbus.Interface(o, "org.pikkoos.GreeterTest1").State())
print(eval(sys.argv[1]))
PY
}

greeter_ready() { # the greeter has its people and the field has the keyboard
  rig_wait '[ "$(gt_json "bool(s[\"users\"])" 2>/dev/null)" = True ]' 60 || {
    cat "$RIG_OUT/labwc.log" >&2
    rig_assert_eq "no state" "state" "the greeter starts under its own labwc"
  }
  rig_wait '[ "$(lock_atspi focused)" = yes ]' 30 || true
}

# ===========================================================================
# The package's own labwc folder, two outputs.
# ===========================================================================
greeter_labwc_up "$GREETER_DATA/labwc" 2
greeter_ready

# --- greeter_covers_every_output: the page on HEADLESS-1, the wallpaper on HEADLESS-2
rig_assert_eq "$(gt_json 's["wallpaper_outputs"]')" "['HEADLESS-2']" "the wallpaper window is on HEADLESS-2"
rig_shot_output out2 HEADLESS-2
PIX="$(rig_pixel out2 720 450)"
if [ "$PIX" = "#000000" ]; then
  rig_assert_eq "$PIX" "a wallpaper pixel" "greeter_covers_every_output: HEADLESS-2 is bare black"
fi
rig_shot_output out1 HEADLESS-1
PIX1="$(rig_pixel out1 20 20)"
[ "$PIX1" != "#000000" ] || rig_assert_eq "$PIX1" "not black" "greeter_covers_every_output: HEADLESS-1 is bare black"

# --- no_alt_f4_or_super_binds_escape_the_greeter
for k in alt+F4 super+Return super+d super alt+Tab ctrl+alt+BackSpace ctrl+alt+Delete super+l alt+F2 super+Left; do
  rig_key "$k" || true
done
sleep 1
kill -0 "$RIG_LABWC_PID" 2>/dev/null || rig_assert_eq "labwc ended" "labwc running" "no_alt_f4_or_super_binds_escape_the_greeter: labwc"
pgrep -x pikko-greeter >/dev/null || rig_assert_eq "greeter ended" "greeter running" "no_alt_f4_or_super_binds_escape_the_greeter: greeter"
rig_assert_eq "$(pgrep -c -x labwc)" 1 "no key started a second compositor or program"
# The config's only bindings open the empty root menu (labwc loads its own
# defaults when a list is empty), and <default /> is never used.
python3 - "$GREETER_DATA/labwc/rc.xml" <<'PY' || rig_assert_eq "other binds" "only the empty menu" "the greeter's rc.xml binds only the empty root menu"
import sys
import xml.etree.ElementTree as ET

root = ET.parse(sys.argv[1]).getroot()
bad = [e.tag for e in root.iter() if e.tag == "default"]
for b in root.iter():
    if b.tag in ("keybind", "mousebind"):
        acts = [(a.get("name"), a.get("menu")) for a in b.iter("action")]
        bad += [a for a in acts if a != ("ShowMenu", "root-menu")]
sys.exit(1 if bad else 0)
PY

# --- labwc_exits_when_greeter_exits (sign in)
rig_wait '[ "$(lock_atspi focused)" = yes ]' 10 || true
lock_type_and_enter "$PASSPHRASE"
rig_wait '! pgrep -x labwc >/dev/null' 3 || {
  cat "$GREETD_LOG" "$RIG_OUT/labwc.log" >&2
  rig_assert_eq "labwc running" "labwc gone" "labwc_exits_when_greeter_exits"
}
rig_assert_eq "$(grep -c '^START ' "$GREETD_LOG")" 1 "the sign-in reached greetd"
rig_down

# ===========================================================================
# right_click_shows_no_menu: the test keybinds add W-F10 (ShowMenu root-menu)
# to a copy of the package's folder; an empty menu draws nothing.
# ===========================================================================
MERGED="$(mktemp -d /tmp/greeter-labwc.XXXXXX)"
RIG_DIR="${RIG_DIR:?}"
rig_labwc_config "$GREETER_DATA/labwc" "$MERGED"
greeter_labwc_up "$MERGED" 1
greeter_ready
rig_shot before
rig_key super+F10
sleep 1
rig_shot after
rig_assert_eq "$(sha256sum <"$RIG_OUT/before.png" | cut -d' ' -f1)" "$(sha256sum <"$RIG_OUT/after.png" | cut -d' ' -f1)" "right_click_shows_no_menu: the root menu draws nothing"
python3 - "$GREETER_DATA/labwc/menu.xml" <<'PY' || rig_assert_eq "has items" "empty" "right_click_shows_no_menu: menu.xml is empty"
import sys
import xml.etree.ElementTree as ET

sys.exit(1 if any(e.tag in ("item", "separator") for e in ET.parse(sys.argv[1]).getroot().iter()) else 0)
PY
rm -rf "$MERGED"
rig_down

echo "GREETER LABWC TEST OK"
