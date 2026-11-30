#!/usr/bin/env bash
# Says whether Ubuntu's labwc has moved past the version pikko-labwc is cut from.
#   os/pikko-labwc/check-upstream.sh
# Prints `up to date` (exit 0), or
#   Ubuntu has labwc <v>, pikko-labwc is cut from <UPSTREAM>
# (exit 1). Exit 2 when the answer cannot be read. It asks `apt-cache policy
# labwc` inside the build image (PIKKO_LABWC_IMAGE, default pikko-labwc-build,
# built from build.Dockerfile when missing). PIKKO_LABWC_APT_POLICY names a
# file holding an `apt-cache policy` answer, used instead (the test's fake).
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
IMAGE="${PIKKO_LABWC_IMAGE:-pikko-labwc-build}"
UPSTREAM="$(tr -d '[:space:]' <"$HERE/UPSTREAM")"

if [ -n "${PIKKO_LABWC_APT_POLICY:-}" ]; then
  policy="$(cat "$PIKKO_LABWC_APT_POLICY")"
else
  if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
    docker build -t "$IMAGE" - <"$HERE/build.Dockerfile" >&2
  fi
  policy="$(docker run --rm "$IMAGE" bash -c 'apt-get update -qq >/dev/null && apt-cache policy labwc')"
fi

candidate="$(sed -n 's/^[[:space:]]*Candidate:[[:space:]]*//p' <<<"$policy" | head -n 1)"
if [ -z "$candidate" ] || [ "$candidate" = "(none)" ]; then
  echo "check-upstream: no labwc candidate in apt's answer" >&2
  exit 2
fi

if [ "$candidate" = "$UPSTREAM" ]; then
  echo "up to date"
else
  echo "Ubuntu has labwc $candidate, pikko-labwc is cut from $UPSTREAM"
  exit 1
fi
