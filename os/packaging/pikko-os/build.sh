#!/usr/bin/env bash
# Builds the arch-all metapackage with dpkg-deb. @VERSION@ comes from the release tag
# (R6): an arch-all package cannot use ${binary:Version} for arch-specific dependencies.
#   os/packaging/pikko-os/build.sh VERSION OUTDIR   -> OUTDIR/pikko-os_VERSION_all.deb
set -euo pipefail
[ "$#" -eq 2 ] || { echo "usage: build.sh VERSION OUTDIR" >&2; exit 2; }
VERSION="$1"
OUT="$2"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
case "$VERSION" in
  *[!A-Za-z0-9.+~-]* | "") echo "build.sh: bad version: $VERSION" >&2; exit 2 ;;
esac
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/pkg/DEBIAN" "$T/pkg/usr/share/doc/pikko-os"
sed "s/@VERSION@/$VERSION/g" "$HERE/control.in" >"$T/pkg/DEBIAN/control"
install -m 644 "$HERE/README" "$T/pkg/usr/share/doc/pikko-os/README"
find "$T/pkg" -type d -exec chmod 755 {} +
dpkg-deb --build --root-owner-group "$T/pkg" "$OUT/pikko-os_${VERSION}_all.deb" >/dev/null
echo "built $OUT/pikko-os_${VERSION}_all.deb"
