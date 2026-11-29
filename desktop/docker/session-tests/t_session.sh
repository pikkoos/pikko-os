#!/usr/bin/env bash
# Session test: pikko-session supervises labwc. With the shipped labwc
# config and the test-hooks pikko-session-start (no systemd), it prepares
# $XDG_RUNTIME_DIR/pikko-wl (0700), gives labwc the session environment,
# labwc runs pikko-session-start (apps socket, trusted.env), SIGTERM is
# forwarded, and pikko-session exits with labwc's status. Uses its own
# runtime folder, not rig_up's labwc; RIG_LABWC (pikko-labwc) is honoured.
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# shellcheck source-path=SCRIPTDIR
set -euo pipefail
cd "$(dirname "$0")/../../.."
# shellcheck source=../rig/rig.sh
. desktop/docker/rig/rig.sh

cargo build -q --manifest-path desktop/Cargo.toml -p pikko-session --features test-hooks
BIN="$PWD/desktop/target/debug"

set -a
# shellcheck source=/dev/null # plain VAR=value lines
. desktop/docker/rig/rig.env
set +a
unset WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP
mkdir -p "$RIG_OUT"
RT="$(mktemp -d /tmp/pikko-session-test.XXXXXX)"
chmod 700 "$RT"
export XDG_RUNTIME_DIR="$RT" XDG_SESSION_ID=7 XDG_CONFIG_HOME="$RT/config"
export PIKKO_SESSION_LABWC="${RIG_LABWC:-labwc}"
export PIKKO_SESSION_LABWC_CONFIG="$PWD/desktop/session/data/labwc"
export PIKKO_SESSION_START="$BIN/pikko-session-start"
export PIKKO_SESSION_NO_SYSTEMD=1
TRUSTED="$RT/pikko/trusted.env"
APPS="$RT/pikko/apps-wayland"
CALLS="$RT/pikko/systemd.calls"

SPID=""
cleanup() {
  if [ -n "$SPID" ]; then
    kill "$SPID" 2>/dev/null || true
    wait "$SPID" 2>/dev/null || true
  fi
  rm -rf "$RT"
}
trap cleanup EXIT

start_session() {
  rm -f "$CALLS"
  "$BIN/pikko-session" >"$RIG_OUT/pikko-session.log" 2>&1 &
  SPID=$!
  if ! rig_wait '[ -S "$APPS" ] && [ -f "$TRUSTED" ] && grep -q "^start_target" "$CALLS"' 20; then
    cat "$RIG_OUT/pikko-session.log"
    rig_assert_eq "not started" "started" "pikko-session brings up labwc and pikko-session-start"
  fi
  LABWC_PID="$(pgrep -P "$SPID" | head -n 1)"
}

stop_wait() { # wait for pikko-session; its exit status goes to RC
  RC=0
  wait "$SPID" || RC=$?
  SPID=""
}

start_session
rig_assert_eq "$(stat -c %a "$RT/pikko-wl")" 700 "pikko-wl is a private folder"
labwc_env="$(tr '\0' '\n' <"/proc/$LABWC_PID/environ")"
for kv in "PIKKO_WL_DIR=$RT/pikko-wl" XDG_CURRENT_DESKTOP=Pikko:wlroots XDG_SESSION_DESKTOP=pikko \
  MOZ_ENABLE_WAYLAND=1 'QT_QPA_PLATFORM=wayland;xcb' ELECTRON_OZONE_PLATFORM_HINT=auto; do
  grep -qxF "$kv" <<<"$labwc_env" || rig_assert_eq "missing" "$kv" "labwc's environment"
done

real="$(sed -n 's/^WAYLAND_DISPLAY=//p' "$TRUSTED")"
case "$real" in
  /*) real_path="$real" ;;
  *) real_path="$RT/$real" ;;
esac
[ -S "$real_path" ] || rig_assert_eq "$real_path" "a socket" "trusted.env names labwc's real socket"
if WAYLAND_DISPLAY="$APPS" wayland-info | grep -q "'zwlr_layer_shell_v1'"; then
  rig_assert_eq "layer shell" "none" "the apps socket of a real session is restricted"
fi
# labwc's Xwayland adds DISPLAY, which is imported too.
first="$(head -n 1 "$CALLS")"
case "$first" in
  "import_env WAYLAND_DISPLAY=$APPS XDG_CURRENT_DESKTOP=Pikko:wlroots XDG_SESSION_ID=7" | \
    "import_env WAYLAND_DISPLAY=$APPS XDG_CURRENT_DESKTOP=Pikko:wlroots XDG_SESSION_ID=7 DISPLAY=:"*) ;;
  *) rig_assert_eq "$first" "import_env WAYLAND_DISPLAY=$APPS XDG_CURRENT_DESKTOP=Pikko:wlroots XDG_SESSION_ID=7 [DISPLAY=…]" \
    "pikko-session-start sees the session environment and imports the session id first" ;;
esac
rig_assert_eq "$(sed -n 2p "$CALLS")" "start_target pikko-session.target" "then the target starts"

# SIGHUP is forwarded (labwc reloads its config) and nothing exits.
kill -HUP "$SPID"
sleep 1
kill -0 "$SPID" 2>/dev/null || rig_assert_eq "exited" "running" "pikko-session survives SIGHUP"
kill -0 "$LABWC_PID" 2>/dev/null || rig_assert_eq "exited" "running" "labwc survives SIGHUP"

# SIGTERM is forwarded; labwc's status (0) is pikko-session's.
kill -TERM "$SPID"
stop_wait
rig_assert_eq "$RC" 0 "pikko-session exits with labwc's status after SIGTERM"
kill -0 "$LABWC_PID" 2>/dev/null && rig_assert_eq "running" "gone" "labwc stopped"
rig_wait '[ ! -e "$TRUSTED" ]' 10 || rig_assert_eq "present" "gone" "trusted.env is removed when the session ends"

# labwc killed: pikko-session reports it as 128 + 9.
start_session
kill -KILL "$LABWC_PID"
stop_wait
rig_assert_eq "$RC" 137 "pikko-session returns labwc's status when labwc is killed"
rig_wait '[ ! -e "$TRUSTED" ]' 10 || rig_assert_eq "present" "gone" "trusted.env is removed when labwc dies"
