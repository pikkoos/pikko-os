#!/usr/bin/env bash
# Runs the rig tests that open and close shell windows and plug outputs, over
# and over, against a labwc under valgrind, and prints what
# stopped it.   os/pikko-labwc/debug/loop.sh ROUNDS LABWC TESTS...
# On a GitHub runner, from the repo root, after building pikko-rig-dbg.
set -u
rounds="$1"; labwc="$2"; shift 2
mkdir -p test-artifacts
for i in $(seq 1 "$rounds"); do
  echo "=== round $i"
  rm -rf test-artifacts/rig
  RIG_IMAGE="${RIG_IMAGE:-pikko-rig-dbg}" RIG_OUT=/src/test-artifacts/rig \
    desktop/docker/rig-run.sh env RIG_LABWC="$labwc" desktop/docker/session-tests/run.sh "$@" \
    >"test-artifacts/round.$i.log" 2>&1
  grep -a "^PASS\|^FAIL" "test-artifacts/round.$i.log" | tr '\n' ' '; echo
  if grep -aqs "Invalid \(read\|write\)" test-artifacts/rig/vg.*  || grep -aq "SIGSEGV\|SIGABRT\|Lost connection" test-artifacts/rig/labwc.log "test-artifacts/round.$i.log"; then
    echo "--- STOP in round $i"
    grep -a -h -m1 -B2 -A70 "Invalid \(read\|write\)" test-artifacts/rig/vg.* | cut -c1-300 | head -150
    mv test-artifacts/rig "test-artifacts/rig.$i"
  fi
done
true
