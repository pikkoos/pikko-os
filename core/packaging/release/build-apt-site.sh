#!/bin/sh
# Builds the signed apt repository. release.yml and phase.yml share it.
#   build-apt-site.sh SITE_DIR POOL_DIR PERCENT_TABLE
# Packages for amd64 and arm64, phase injection, Release (Origin: Pikko,
# Codename: stable), signed with the armored key in $PIKKO_APT_SIGNING_KEY.
# POOL_DIR is SITE_DIR/pool or a directory that is copied there.
# Needs apt-ftparchive (apt-utils), gpg (gnupg), gzip.
set -eu
[ "$#" -eq 3 ] || { echo "usage: build-apt-site.sh SITE_DIR POOL_DIR PERCENT_TABLE" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
site=$(cd "$1" && pwd)
[ -d "$2" ] || { echo "build-apt-site: no pool directory: $2" >&2; exit 1; }
pool=$(cd "$2" && pwd)
[ -f "$3" ] || { echo "build-apt-site: no percent table: $3" >&2; exit 1; }
table=$(cd "$(dirname "$3")" && pwd)/$(basename "$3")
[ -n "${PIKKO_APT_SIGNING_KEY:-}" ] || { echo "build-apt-site: PIKKO_APT_SIGNING_KEY is not set" >&2; exit 1; }

if [ "$pool" != "$site/pool" ]; then
    mkdir -p "$site/pool"
    cp -R "$pool/." "$site/pool/"
fi

cd "$site"
rm -rf dists
for arch in amd64 arm64; do
    d="dists/stable/main/binary-$arch"
    mkdir -p "$d"
    apt-ftparchive --arch "$arch" packages pool > "$d/Packages"
    sh "$here/phase-packages.sh" "$d/Packages" "$table"
    gzip -9kf "$d/Packages"
done
apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=Pikko \
    -o APT::FTPArchive::Release::Label=Pikko \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o "APT::FTPArchive::Release::Architectures=amd64 arm64" \
    -o APT::FTPArchive::Release::Components=main \
    release dists/stable > Release.tmp
# Written outside dists/stable, so the Release file does not list itself.
mv Release.tmp dists/stable/Release
GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'rm -rf "$GNUPGHOME"' EXIT
printf '%s\n' "$PIKKO_APT_SIGNING_KEY" | gpg --batch --quiet --import
gpg --batch --yes --armor --detach-sign -o dists/stable/Release.gpg dists/stable/Release
gpg --batch --yes --clearsign -o dists/stable/InRelease dists/stable/Release
gpg --batch --export > pikko-archive-keyring.gpg
