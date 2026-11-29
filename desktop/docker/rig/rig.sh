# shellcheck shell=bash
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# Headless test-rig helpers. Source inside the pikko-rig image:
#   . desktop/docker/rig/rig.sh
#   rig_up; trap rig_down EXIT
#
# rig_up [--outputs N] [--labwc-config DIR]   start dbus + labwc (1440x900 outputs)
# rig_down                                     stop everything rig_* started
# rig_shot NAME                                grim to $RIG_OUT/NAME.png
# rig_pixel NAME X Y                           print #RRGGBB of that pixel
# rig_type TEXT                                type TEXT (wtype)
# rig_key KEYSPEC                              e.g. super, Return, super+F11, ctrl+shift+t
# rig_wait CMD TIMEOUT_S                       poll CMD every 0.1 s until it succeeds
# rig_output_add / rig_output_remove           plug / unplug HEADLESS-2 (W-F11 / W-F12)
# rig_mem PID…                                 summed PSS in kB
# rig_atspi_dump                               AT-SPI tree as JSON on stdout
# rig_mock_start TEMPLATE…                     python3-dbusmock templates on a private system bus
# rig_mock_systemd                             session-bus systemd1 mock; calls go to $RIG_SYSTEMD_CALLS
# rig_assert_eq A B MSG                        exit 1 with MSG unless A = B
#
# Limits: only one extra screen exists, and it is always HEADLESS-2 (after
# rig_up --outputs 2 or more it already exists, so rig_output_add fails).
# rig_up holds one virtual keyboard for 50 minutes; a longer run loses it.

RIG_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RIG_OUT="${RIG_OUT:-/tmp/rig-out}"
RIG_PIDS=()

rig_log() { echo "rig: $*" >&2; }

# Starts a background process whose PID rig_down kills; sets RIG_LAST_PID.
rig_spawn() {
  "$@" &
  RIG_LAST_PID=$!
  RIG_PIDS+=("$RIG_LAST_PID")
}

rig_wait() {
  local cmd="$1" timeout_s="$2" deadline
  deadline=$(($(date +%s) + timeout_s))
  until eval "$cmd" >/dev/null 2>&1; do
    if [ "$(date +%s)" -ge "$deadline" ]; then
      return 1
    fi
    sleep 0.1
  done
}

rig_assert_eq() {
  if [ "$1" != "$2" ]; then
    echo "RIG ASSERT FAILED: $3: got '$1', want '$2'" >&2
    exit 1
  fi
}

# Copies DIR (if any) and appends labwc-test/rc.xml to its rc.xml. Children of
# a test section whose tag the base already has (e.g. <keyboard>) are merged in.
rig_labwc_config() {
  local base="$1" out="$2"
  mkdir -p "$out"
  if [ -n "$base" ]; then
    cp -R "$base/." "$out/"
  fi
  python3 - "$out/rc.xml" "$RIG_DIR/labwc-test/rc.xml" <<'PY'
import os
import sys
import xml.etree.ElementTree as ET

out_path, extra_path = sys.argv[1], sys.argv[2]
local = lambda tag: tag.rsplit("}", 1)[-1]
if os.path.exists(out_path):
    tree = ET.parse(out_path)
else:
    tree = ET.ElementTree(ET.Element("labwc_config"))
root = tree.getroot()
for section in ET.parse(extra_path).getroot():
    same = [c for c in root if local(c.tag) == local(section.tag)]
    if same:
        same[0].extend(list(section))
    else:
        root.append(section)
tree.write(out_path, encoding="utf-8", xml_declaration=True)
PY
}

rig_output_names() {
  wlr-randr | grep -o '^[^ ]*'
}

rig_up() {
  local outputs=1 config=""
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --outputs) outputs="$2"; shift 2 ;;
      --labwc-config) config="$2"; shift 2 ;;
      *) rig_log "rig_up: unknown option $1"; return 2 ;;
    esac
  done

  set -a
  # shellcheck source=/dev/null # plain VAR=value lines
  . "$RIG_DIR/rig.env"
  set +a
  export WLR_HEADLESS_OUTPUTS="$outputs"
  export GDK_BACKEND=wayland
  unset DISPLAY WAYLAND_DISPLAY

  mkdir -p "$RIG_OUT"
  RIG_RUNTIME="$(mktemp -d /tmp/rig-runtime.XXXXXX)"
  chmod 700 "$RIG_RUNTIME"
  export XDG_RUNTIME_DIR="$RIG_RUNTIME"

  # Private session bus. AT-SPI's bus launcher is D-Bus activated from it.
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$RIG_RUNTIME/bus"
  rig_spawn dbus-daemon --session --nofork --nopidfile --address="$DBUS_SESSION_BUS_ADDRESS"
  rig_wait '[ -S "$RIG_RUNTIME/bus" ]' 10 || { rig_log "session bus did not start"; return 1; }

  rig_labwc_config "$config" "$RIG_RUNTIME/labwc"
  rig_spawn labwc -C "$RIG_RUNTIME/labwc" >"$RIG_OUT/labwc.log" 2>&1
  # shellcheck disable=SC2034 # for tests (rig_mem "$RIG_LABWC_PID")
  RIG_LABWC_PID="$RIG_LAST_PID"
  if ! rig_wait '[ -S "$RIG_RUNTIME/wayland-0" ] && WAYLAND_DISPLAY=wayland-0 wlr-randr' 15; then
    rig_log "labwc did not start:"
    cat "$RIG_OUT/labwc.log" >&2
    return 1
  fi
  export WAYLAND_DISPLAY=wayland-0

  # Hold one virtual keyboard for the whole run (50 min), so the seat always
  # has a keyboard. Otherwise clients bind wl_keyboard only when the first
  # rig_type connects, and its first key is lost.
  rig_spawn wtype -s 3000000
  sleep 0.2

  rig_output_place
}

# Every output 1440x900, left to right in name order (HEADLESS-1 at 0,0).
rig_output_place() {
  local name x=0
  for name in $(rig_output_names | sort -V); do
    wlr-randr --output "$name" --custom-mode 1440x900 --pos "$x,0"
    x=$((x + 1440))
  done
}

rig_down() {
  local i
  for ((i = ${#RIG_PIDS[@]} - 1; i >= 0; i--)); do
    kill "${RIG_PIDS[i]}" 2>/dev/null || true
  done
  for i in "${RIG_PIDS[@]}"; do
    wait "$i" 2>/dev/null || true
  done
  RIG_PIDS=()
  if [ -n "${RIG_RUNTIME:-}" ]; then
    rm -rf "$RIG_RUNTIME"
  fi
}

rig_shot() {
  grim "$RIG_OUT/$1.png"
}

rig_pixel() {
  python3 - "$RIG_OUT/$1.png" "$2" "$3" <<'PY'
import sys
from PIL import Image

r, g, b = Image.open(sys.argv[1]).convert("RGB").getpixel((int(sys.argv[2]), int(sys.argv[3])))
print(f"#{r:02X}{g:02X}{b:02X}")
PY
}

rig_type() {
  wtype -- "$1"
}

rig_key() {
  local parts part key i args=() mods=()
  IFS='+' read -r -a parts <<<"$1"
  key="${parts[${#parts[@]} - 1]}"
  for ((i = 0; i < ${#parts[@]} - 1; i++)); do
    part="${parts[i],,}"
    case "$part" in
      super | logo | win) mods+=(logo) ;;
      ctrl | control) mods+=(ctrl) ;;
      alt | shift | altgr) mods+=("$part") ;;
      *) rig_log "rig_key: unknown modifier $part"; return 2 ;;
    esac
  done
  if [ "${#parts[@]}" -eq 1 ]; then
    case "${key,,}" in # a lone modifier is pressed as its own key
      super | logo | win) key=Super_L ;;
      ctrl | control) key=Control_L ;;
      alt) key=Alt_L ;;
      shift) key=Shift_L ;;
    esac
  fi
  for part in "${mods[@]}"; do args+=(-M "$part"); done
  args+=(-k "$key")
  for ((i = ${#mods[@]} - 1; i >= 0; i--)); do args+=(-m "${mods[i]}"); done
  wtype "${args[@]}"
}

# Plugs in HEADLESS-2 (W-F11) and places it right of HEADLESS-1. HEADLESS-2
# already exists after rig_up --outputs 2 or more, so then this fails.
rig_output_add() {
  rig_key super+F11
  rig_wait 'rig_output_names | grep -qx HEADLESS-2' 10 || return 1
  rig_output_place
}

# Unplugs HEADLESS-2 (W-F12).
rig_output_remove() {
  rig_key super+F12
  rig_wait '! rig_output_names | grep -qx HEADLESS-2' 10
}

rig_mem() {
  local pid total=0 kb
  for pid in "$@"; do
    kb="$(awk '/^Pss:/ {print $2}' "/proc/$pid/smaps_rollup")"
    total=$((total + kb))
  done
  echo "$total"
}

rig_atspi_dump() {
  python3 - <<'PY'
import json
import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

MAX_DEPTH, MAX_NODES = 64, 20000
count = 0


def node(acc, depth):
    global count
    count += 1
    out = {"role": acc.get_role_name(), "name": acc.get_name() or ""}
    if depth < MAX_DEPTH and count < MAX_NODES:
        kids = []
        for i in range(acc.get_child_count()):
            child = acc.get_child_at_index(i)
            if child is not None:
                kids.append(node(child, depth + 1))
        out["children"] = kids
    return out


try:
    print(json.dumps(node(Atspi.get_desktop(0), 0)))
except Exception as e:  # the dump is a test probe: say why it failed
    print(f"rig_atspi_dump: {e}", file=sys.stderr)
    sys.exit(1)
PY
}

rig_bus_has() { # BUS NAME
  dbus-send "--$1" --print-reply --dest=org.freedesktop.DBus / \
    org.freedesktop.DBus.NameHasOwner "string:$2" 2>/dev/null | grep -q 'boolean true'
}

rig_mock_start() {
  local t name
  if [ -z "${RIG_SYSTEM_BUS:-}" ]; then
    export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$RIG_RUNTIME/system_bus"
    rig_spawn dbus-daemon --config-file=/usr/share/dbus-1/session.conf --nofork --nopidfile \
      --address="$DBUS_SYSTEM_BUS_ADDRESS"
    rig_wait '[ -S "$RIG_RUNTIME/system_bus" ]' 10 || { rig_log "system bus did not start"; return 1; }
    RIG_SYSTEM_BUS=1
  fi
  for t in "$@"; do
    name="$(python3 -c 'import importlib, sys; print(importlib.import_module("dbusmock.templates." + sys.argv[1]).BUS_NAME)' "$t")"
    rig_spawn python3 -m dbusmock --system --template "$t" -l "$RIG_OUT/mock-$t.calls" >"$RIG_OUT/mock-$t.log" 2>&1
    rig_wait "rig_bus_has system $name" 10 || { rig_log "mock $t did not start"; cat "$RIG_OUT/mock-$t.log" >&2; return 1; }
  done
}

rig_mock_systemd() {
  export RIG_SYSTEMD_CALLS="$RIG_OUT/systemd.calls"
  rig_spawn python3 -m dbusmock --session -l "$RIG_SYSTEMD_CALLS" \
    org.freedesktop.systemd1 /org/freedesktop/systemd1 org.freedesktop.systemd1.Manager \
    >"$RIG_OUT/mock-systemd.log" 2>&1
  rig_wait 'rig_bus_has session org.freedesktop.systemd1' 10 || { rig_log "systemd mock did not start"; return 1; }
  gdbus call --session -d org.freedesktop.systemd1 -o /org/freedesktop/systemd1 \
    -m org.freedesktop.DBus.Mock.AddMethods org.freedesktop.systemd1.Manager \
    "[('StartUnit', 'ss', 'o', 'ret = \"/org/freedesktop/systemd1/job/1\"'), ('ResetFailedUnit', 's', '', '')]" >/dev/null
}
