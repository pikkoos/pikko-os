#!/usr/bin/env bash
# Probes P1-P6 of spike B, run inside the pikko-rig-calamares container (see run.sh).
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
FAILS=0
pass() { echo "$1 PASS $2"; }
fail() { echo "$1 FAIL $2"; FAILS=$((FAILS + 1)); }

echo "== environment"
calamares --version 2>&1 | head -n 3 || true
dpkg -s calamares 2>/dev/null | grep -E '^(Package|Version):' || true
find /usr/lib/*/calamares/modules /usr/share/calamares/modules -maxdepth 1 2>/dev/null | sort | head -n 80

PROBE="$HERE/module-probe"
for p in P1 P2 P3 P4 P4b P5; do
  [ -d "$PROBE" ] || fail "$p" "module-probe/ missing"
done
fail P6 "not probed (module-probe/ missing)"
[ "$FAILS" -eq 0 ]
