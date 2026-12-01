#!/usr/bin/env bash
# Temporary diagnostics for Task 10 (removed before the task ends).
# shellcheck disable=SC2016
set -uo pipefail
cd "$(dirname "$0")/../../.." || exit 2
. desktop/docker/rig/rig.sh
. desktop/docker/session-tests/shell.sh
. desktop/docker/session-tests/lock.sh
trap rig_down EXIT
lock_build || exit 1
lock_rig_up --outputs 2
lock_start
lock_wait_covered
for t in 1 2 4 8; do
  sleep "$t"
  for o in HEADLESS-1 HEADLESS-2; do
    rig_shot_output "d$o" "$o"
    echo "t+$t $o $(rig_pixel "d$o" 5 5) $(rig_pixel "d$o" 100 100) $(rig_pixel "d$o" 720 450)"
  done
done
lock_state
wlr-randr
cat "$LOCK_LOG"
