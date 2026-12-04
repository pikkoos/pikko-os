#!/usr/bin/env bash
# Rebuilds Ubuntu's labwc source package as pikko-labwc. Runs inside the
# build image (build-run.sh mounts this folder at /pkg):
#   build.sh [--test-hooks]
# Writes out/pikko-labwc_<version>_<arch>.deb, and with --test-hooks an
# extracted tree out/test/usr/bin/labwc built with -Dpikko_test_hooks=true.
# With no patches the result behaves exactly like Ubuntu's labwc.
set -euo pipefail

PKG="$(cd "$(dirname "$0")" && pwd)"
WORK="${PIKKO_LABWC_WORK:-/work}"
TEST_HOOKS=0
case "${1:-}" in
  --test-hooks) TEST_HOOKS=1 ;;
  "") ;;
  *) echo "usage: build.sh [--test-hooks]" >&2; exit 2 ;;
esac

UPSTREAM="$(tr -d '[:space:]' <"$PKG/UPSTREAM")"
VERSION="${UPSTREAM}pikko1"

rm -rf "$WORK" "$PKG/out"
mkdir -p "$WORK" "$PKG/out"
cd "$WORK"
apt-get update -qq
apt-get source "labwc=$UPSTREAM"
SRC="$(find . -maxdepth 1 -type d -name 'labwc-*' | head -n 1)"
cd "$SRC"

# Patches: each patches/*.patch, in the order patches/series lists them.
mkdir -p debian/patches
shopt -s nullglob
for p in "$PKG"/patches/*.patch; do
  cp "$p" debian/patches/
done
shopt -u nullglob
grep -v '^[[:space:]]*\(#\|$\)' "$PKG/patches/series" >>debian/patches/series || true

# pikko_shell_control_v1 has one source, protocols/ here (the Rust bindings
# in core/pikko-wl-protocols read the same file). The compositor's copy leaves
# the window argument untyped: labwc then needs no wlr-foreign-toplevel type
# table and tells a window handle from any other object itself (the
# unknown_window error). The wire format is the same.
SHELL_XML=pikko-shell-control-v1.xml
grep -q 'interface="zwlr_foreign_toplevel_handle_v1"' "$PKG/protocols/$SHELL_XML" \
  || { echo "build.sh: $SHELL_XML no longer types the window argument; update build.sh" >&2; exit 1; }
sed 's/ interface="zwlr_foreign_toplevel_handle_v1"//' "$PKG/protocols/$SHELL_XML" >"protocols/$SHELL_XML"

# Rename the binary package (R22): pikko-labwc stands in for labwc.
sed -i -e '/^Package: labwc$/{
s/.*/Package: pikko-labwc/
r '"$PKG"'/debian/control.in
}' debian/control
for f in debian/labwc.*; do
  mv "$f" "debian/pikko-labwc.${f#debian/labwc.}"
done

DEBFULLNAME="Pikko OS" DEBEMAIL="pikko-os@localhost" \
  dch --newversion "$VERSION" --distribution "$(dpkg-parsechangelog -S Distribution)" \
      --force-distribution "Rebuild as pikko-labwc (Provides, Conflicts and Replaces labwc)."

dpkg-buildpackage -us -uc -b
cp ../pikko-labwc_"${VERSION}"_*.deb "$PKG/out/"

if [ "$TEST_HOOKS" -eq 1 ]; then
  # dpkg-buildpackage unapplies the series after building; apply it again so
  # the test binary carries the same patches as the .deb.
  rc=0
  QUILT_PATCHES=debian/patches quilt push -a -q || rc=$?
  [ "$rc" -eq 0 ] || [ "$rc" -eq 2 ] || exit "$rc"
  OPTS=(--prefix=/usr --buildtype=release)
  if grep -q pikko_test_hooks meson_options.txt; then
    OPTS+=(-Dpikko_test_hooks=true)
  else
    echo "build.sh: this source has no pikko_test_hooks option (no patch applied); building stock" >&2
  fi
  meson setup "$WORK/hooks-build" "${OPTS[@]}"
  ninja -C "$WORK/hooks-build"
  DESTDIR="$PKG/out/test" meson install -C "$WORK/hooks-build" --no-rebuild
fi
chmod -R a+rX "$PKG/out"
