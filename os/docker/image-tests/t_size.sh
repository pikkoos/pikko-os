#!/usr/bin/env bash
# Image tests, size and layout (plan Task 17; build role; run.sh sets IMG_*).
#   iso_fits_github_asset_limit, iso_has_task3_layout
# The floor build (real archive set of packages.list + floor-extra.list, real SP6
# debs, stubs for SP1-5) must be under 1,900,000,000 bytes, leaving 100 MB for
# Pikko's own SP1-5 debs; any build must be under 2,000,000,000 (GitHub asset).
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=os/docker/image-tests/lib.sh
. "$HERE/lib.sh"

FLOOR_LIMIT=1900000000
ASSET_LIMIT=2000000000

iso_path() { echo "$IMG_OUT/pikko-os-$IMG_VERSION-amd64.iso"; }

iso_fits_github_asset_limit() {
  local t=iso_fits_github_asset_limit iso sz k
  iso="$(iso_path)"
  [ -s "$iso" ] || { bad $t "no ISO at $iso"; return; }
  sz="$(stat -c %s "$iso")"
  k="$(sed -n 's/^TRIM_UPTO=//p' "$IMG_OUT/build-info.txt" 2>/dev/null)"
  (cd "$IMG_OUT" && sha256sum -c --status SHA256SUMS) || { bad $t "SHA256SUMS does not match"; return; }
  [ "$sz" -lt "$ASSET_LIMIT" ] || { bad $t "$sz bytes is not under $ASSET_LIMIT (trim steps 1..${k:-?} applied)"; return; }
  [ "$sz" -lt "$FLOOR_LIMIT" ] || { bad $t "floor build is $sz bytes, not under $FLOOR_LIMIT (trim steps 1..${k:-?} applied)"; return; }
  ok $t "$sz bytes with trim steps 1..${k:-0}; $((FLOOR_LIMIT - sz)) under the floor limit"
}

iso_has_task3_layout() {
  local t=iso_has_task3_layout iso l f
  iso="$(iso_path)"
  [ -s "$iso" ] || { bad $t "no ISO"; return; }
  l="$(xorriso -indev "$iso" -find / -type f 2>/dev/null)"
  for f in /casper/vmlinuz /casper/initrd /casper/filesystem.squashfs /casper/filesystem.size /casper/filesystem.manifest /.disk/info /boot/grub/grub.cfg /boot/grub/i386-pc/eltorito.img /EFI/boot/grub.cfg; do
    echo "$l" | grep -qx "'$f'" || { bad $t "missing $f"; return; }
  done
  xorriso -indev "$iso" -report_el_torito plain 2>/dev/null | grep -q 'El Torito boot img' || { bad $t "no El Torito boot images"; return; }
  xorriso -indev "$iso" -report_system_area plain 2>/dev/null | grep -qi 'GPT.*EFI\|EFI.*GPT\|appended' || true
  osirrox -indev "$iso" -extract /.disk/info "$IMG_WORK/disk-info" >/dev/null 2>&1
  grep -q '^Pikko OS' "$IMG_WORK/disk-info" || { bad $t ".disk/info does not name Pikko OS"; return; }
  osirrox -indev "$iso" -extract /boot/grub/grub.cfg "$IMG_WORK/grub.cfg" >/dev/null 2>&1
  grep -q 'boot=casper quiet splash panic=10' "$IMG_WORK/grub.cfg" || { bad $t "grub.cfg lacks Task 3's production command line"; return; }
  ok $t
}

iso_fits_github_asset_limit
iso_has_task3_layout
img_done t_size
