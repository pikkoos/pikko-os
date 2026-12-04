#!/usr/bin/env bash
# Builds the eleven Pikko packages at one version (plan R6, Task 15), inside the
# build stage of os/docker/release-package.Dockerfile (repo at /src):
#   bash os/docker/release-build.sh VERSION OUTDIR
#   pikko, pikko-desktop, pikko-apps, pikko-greeter  cargo-deb, --deb-version VERSION
#   pikko-labwc                                      SP2: Ubuntu's labwc source rebuilt
#   pikko-branding                                   SP3: arch-all, dpkg-deb
#   pikko-convert, pikko-system, pikko-live,
#   pikko-os, pikko-os-image                         os/packaging/build-debs.sh
# Fails closed: a package whose source is not on this branch stops the build, so a
# release can never go out with a smaller set than the eleven.
set -euo pipefail
[ "$#" -eq 2 ] || { echo "usage: release-build.sh VERSION OUTDIR" >&2; exit 2; }
VERSION="$1"
mkdir -p "$2"
OUT="$(cd "$2" && pwd)"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
need() { # PATH WHAT
  [ -e "$1" ] || { echo "release-build: $2 is not on this branch yet ($1 is missing); a release needs all eleven packages" >&2; exit 1; }
}

# The UI is built once: the shell, the app host and the greeter embed it, and
# their build.rs scripts would otherwise run npm in the same folder at once.
(cd desktop/ui && npm ci && node build.mjs)
export PIKKO_UI_DIST="$ROOT/desktop/ui/dist"

# pikko (the agent core and the pikko command)
cargo build --release --locked --manifest-path core/Cargo.toml -p agentd -p pikko-cli
cargo deb --manifest-path core/Cargo.toml -p agentd --no-build --deb-version "$VERSION" --output "$OUT/"

# pikko-desktop, pikko-apps and pikko-greeter: the shipped crates only, never
# rig-probe, never the test-hooks feature.
need desktop/greeter/Cargo.toml "pikko-greeter (SP3)"
cargo build --release --locked --manifest-path desktop/Cargo.toml \
  -p pikko-shell -p pikko-session -p pikko-app-host -p pikko-terminal -p pikko-greeter -p pikko-lock
for crate in pikko-shell pikko-app-host pikko-greeter; do
  cargo deb --manifest-path desktop/Cargo.toml -p "$crate" --no-build --deb-version "$VERSION" --output "$OUT/"
done

# pikko-labwc (SP2). Its version comes from the Ubuntu source package it rebuilds
# (<upstream>pikko1), so it is the one package that does not carry the tag.
need os/pikko-labwc/build.sh "pikko-labwc (SP2)"
PIKKO_LABWC_WORK=/tmp/labwc-work bash os/pikko-labwc/build.sh
cp os/pikko-labwc/out/pikko-labwc_*.deb "$OUT/"

# pikko-branding (SP3, arch-all)
need os/branding/build-package.sh "pikko-branding (SP3)"
sh os/branding/build-package.sh "$OUT" "$VERSION"

# pikko-convert, pikko-system, pikko-live, pikko-os, pikko-os-image
PIKKO_VERSION="$VERSION" bash os/packaging/build-debs.sh --arch "$(dpkg --print-architecture)" "$OUT"

ls -1 "$OUT"
