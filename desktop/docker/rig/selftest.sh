#!/usr/bin/env bash
# Rig self-test: a gtk4-layer-shell WebKit view renders under headless labwc,
# takes typed text, runs one web process, survives an output hot-plug and
# shows up in AT-SPI. Run it through the rig:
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

rig_up
trap rig_down EXIT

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

rig_output_add || true
rig_assert_eq "$(rig_output_names | grep -cx HEADLESS-2)" "1" "W-F11 adds HEADLESS-2"

has_entry='rig_atspi_dump | python3 -c "import json, sys
def roles(n):
    yield n[\"role\"]
    for c in n.get(\"children\", []):
        yield from roles(c)
sys.exit(0 if \"entry\" in roles(json.load(sys.stdin)) else 1)"'
rig_wait "$has_entry" 20 || true
rig_atspi_dump >"$RIG_OUT/atspi.json" || true
rig_assert_eq "$(grep -o '"role": "entry"' "$RIG_OUT/atspi.json" | head -n 1)" '"role": "entry"' "AT-SPI shows the text entry"

# shellcheck disable=SC2046 # one PID per word
echo "PSS labwc=$(rig_mem "$RIG_LABWC_PID")kB probe=$(rig_mem "$PROBE_PID")kB" \
  "web=$(rig_mem $(web_pids WebKitWebProcess))kB net=$(rig_mem $(web_pids WebKitNetworkProcess))kB"
echo "RIG SELFTEST OK"
