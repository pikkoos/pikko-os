#!/usr/bin/env bash
# Rig self-test: a gtk4-layer-shell WebKit view renders under headless labwc,
# takes typed text, runs one web process, shows up in AT-SPI, survives
# plugging and unplugging any output (HEADLESS-1 included), and the rig
# restarts cleanly in one script. Run it through the rig:
#   desktop/docker/rig-run.sh desktop/docker/rig/selftest.sh
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# shellcheck source-path=SCRIPTDIR
set -euo pipefail
cd "$(dirname "$0")/../../.."
# shellcheck source=rig.sh
. desktop/docker/rig/rig.sh

# RIG_PROBE_PROFILE=release measures an optimised probe (default: debug).
PROFILE="${RIG_PROBE_PROFILE:-debug}"
cargo build --manifest-path desktop/Cargo.toml -p rig-probe --profile "${PROFILE/debug/dev}"
PROBE="$PWD/desktop/target/$PROFILE/rig-probe"

trap rig_down EXIT
rig_up

# Real web and network processes only, not their bubblewrap launchers.
web_pids() { pgrep -f "^/usr/lib/[^ ]*/webkitgtk-6.0/$1" || true; }

rig_spawn "$PROBE" >"$RIG_OUT/probe.log" 2>&1
PROBE_PID="$RIG_LAST_PID"
if ! rig_wait 'grep -qx loaded "$RIG_OUT/probe.log"' 60; then
  cat "$RIG_OUT/probe.log" >&2
  rig_assert_eq "no load" "loaded" "probe page loads"
fi

rig_wait 'rig_shot shot && [ "$(rig_pixel shot 20 20)" = "#FF8A66" ]' 15 || true
rig_shot shot
rig_assert_eq "$(rig_pixel shot 20 20)" "#FF8A66" "the layer-shell web view draws the page"

rig_type hello
rig_wait 'grep -qx title=hello "$RIG_OUT/probe.log"' 10 || true
rig_assert_eq "$(grep -x title=hello "$RIG_OUT/probe.log" | tail -n 1)" "title=hello" "typed text reaches the page"

rig_assert_eq "$(web_pids WebKitWebProcess | wc -l)" "1" "one web process"

outputs() { rig_output_names | sort -V | paste -sd' '; }

rig_output_add || true
rig_assert_eq "$(outputs)" "HEADLESS-1 HEADLESS-2" "rig_output_add plugs in HEADLESS-2"

has_entry='rig_atspi_dump | python3 -c "import json, sys
def roles(n):
    yield n[\"role\"]
    for c in n.get(\"children\", []):
        yield from roles(c)
sys.exit(0 if \"entry\" in roles(json.load(sys.stdin)) else 1)"'
rig_wait "$has_entry" 20 || true
rig_atspi_dump >"$RIG_OUT/atspi.json" || true
rig_assert_eq "$(grep -o '"role": "entry"' "$RIG_OUT/atspi.json" | head -n 1)" '"role": "entry"' "AT-SPI shows the text entry"

# Measured now: unplugging HEADLESS-1 below takes the probe's surface away.
# shellcheck disable=SC2046 # one PID per word
PSS="PSS labwc=$(rig_mem "$RIG_LABWC_PID")kB probe=$(rig_mem "$PROBE_PID")kB\
 web=$(rig_mem $(web_pids WebKitWebProcess))kB net=$(rig_mem $(web_pids WebKitNetworkProcess))kB"

# Any output can be unplugged, including HEADLESS-1, and plugged back.
rig_output_remove HEADLESS-1 || true
rig_assert_eq "$(outputs)" "HEADLESS-2" "rig_output_remove HEADLESS-1 leaves only HEADLESS-2"
rig_output_add HEADLESS-1 || true
rig_assert_eq "$(outputs)" "HEADLESS-1 HEADLESS-2" "rig_output_add HEADLESS-1 plugs it back"
rig_shot_output h1 HEADLESS-1
rig_assert_eq "$(python3 -c 'import sys; from PIL import Image; print(Image.open(sys.argv[1]).size)' "$RIG_OUT/h1.png")" \
  "(1440, 900)" "the re-plugged HEADLESS-1 is 1440x900"
# The short W-F12 / W-F11 bindings unplug and replug HEADLESS-2.
rig_key super+F12
rig_wait '[ "$(outputs)" = HEADLESS-1 ]' 10 || true
rig_assert_eq "$(outputs)" "HEADLESS-1" "W-F12 unplugs HEADLESS-2"
rig_key super+F11
rig_wait '[ "$(outputs)" = "HEADLESS-1 HEADLESS-2" ]' 10 || true
rig_assert_eq "$(outputs)" "HEADLESS-1 HEADLESS-2" "W-F11 plugs HEADLESS-2 back"

# rig_down then rig_up starts clean: a fresh runtime, compositor and buses.
OLD_RUNTIME="$RIG_RUNTIME"
rig_mock_start logind
rig_down
rig_assert_eq "${RIG_SYSTEM_BUS:-}${DBUS_SYSTEM_BUS_ADDRESS:-}${RIG_LABWC_PID:-}${WAYLAND_DISPLAY:-}" "" \
  "rig_down forgets the rig's state"
rig_up
rig_assert_eq "$(outputs)" "HEADLESS-1" "the second rig_up has one output"
rig_mock_start logind || true
rig_assert_eq "$(rig_bus_has system org.freedesktop.login1 && echo up)" "up" "a mock starts after a restart"
rig_assert_eq "${DBUS_SYSTEM_BUS_ADDRESS#"unix:path=$OLD_RUNTIME"}" "$DBUS_SYSTEM_BUS_ADDRESS" \
  "the new system bus is not the old one"

echo "$PSS"
echo "RIG SELFTEST OK"
