#!/usr/bin/env bash
# Conversion tests, run in the OS rig's build role (they need root, chroot and mounts):
#   os/docker/os-run.sh --privileged os/docker/convert-tests/run.sh [t_NAME ...]
# With no names, every t_*.sh in this directory runs. Each test is its own script and
# prints its own OK line; this runner stops at the first failure.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [ "$#" -eq 0 ]; then
  set -- "$HERE"/t_*.sh
fi
for t in "$@"; do
  case "$t" in
    /*) script="$t" ;;
    *) script="$HERE/${t%.sh}.sh" ;;
  esac
  [ -f "$script" ] || { echo "run.sh: no such test: $t" >&2; exit 2; }
  echo "== $(basename "$script")"
  bash "$script"
done
