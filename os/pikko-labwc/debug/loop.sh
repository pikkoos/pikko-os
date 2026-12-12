#!/usr/bin/env bash
# Runs the rig tests that open and close shell windows and plug outputs, over
# and over, against a labwc under AddressSanitizer or gdb, and prints what
# stopped it.   os/pikko-labwc/debug/loop.sh ROUNDS LABWC TESTS...
# On a GitHub runner, from the repo root, after building pikko-rig-asan.
set -u
rounds="$1"; labwc="$2"; shift 2
mkdir -p test-artifacts
for i in $(seq 1 "$rounds"); do
  echo "=== round $i"
  rm -rf test-artifacts/rig
  RIG_IMAGE="${RIG_IMAGE:-pikko-rig-asan}" RIG_OUT=/src/test-artifacts/rig \
    desktop/docker/rig-run.sh env RIG_LABWC="$labwc" desktop/docker/session-tests/run.sh "$@" \
    >"test-artifacts/round.$i.log" 2>&1
  grep -a "^PASS\|^FAIL" "test-artifacts/round.$i.log" | tr '\n' ' '; echo
  if ls test-artifacts/rig/asan.* >/dev/null 2>&1 || grep -aq "SIGSEGV\|SIGABRT\|Lost connection" test-artifacts/rig/labwc.log "test-artifacts/round.$i.log"; then
    echo "--- STOP in round $i"
    cut -c1-300 test-artifacts/rig/asan.* 2>/dev/null | head -120
    mv test-artifacts/rig "test-artifacts/rig.$i"
  fi
done
true
