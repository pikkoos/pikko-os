#!/usr/bin/env bash
# Runs computer-control tests inside the rig:
#   desktop/docker/rig-run.sh desktop/docker/cc-tests/run.sh [NAME…]
# NAME runs t_NAME.sh; with no NAME every t_*.sh runs. Every test runs on the
# trusted-socket layout with the test-hook labwc build; a test that needs
# stock behaviour unsets RIG_LABWC and RIG_TRUSTED itself.
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE/../../.." || exit 1

export RIG_LABWC=/src/os/pikko-labwc/out/test/usr/bin/labwc
export RIG_TRUSTED=1

names=("$@")
if [ "${#names[@]}" -eq 0 ]; then
  for f in "$HERE"/t_*.sh; do
    [ -e "$f" ] || continue
    f="${f##*/t_}"
    names+=("${f%.sh}")
  done
fi

failed=0
for name in "${names[@]}"; do
  if [ -f "$HERE/t_$name.sh" ] && bash "$HERE/t_$name.sh"; then
    echo "PASS $name"
  else
    echo "FAIL $name"
    failed=1
  fi
done

if [ "$failed" -ne 0 ]; then
  exit 1
fi
echo "ALL CC TESTS PASSED"
