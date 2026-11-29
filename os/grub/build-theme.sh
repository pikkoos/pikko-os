#!/bin/sh
# Build the Pikko GRUB theme into one folder: theme.txt, fonts (.pf2), images,
# icons and the font licence texts. Deterministic: same inputs, same bytes.
#   build-theme.sh <outdir>
# Needs grub-mkfont (grub-common), fonts-inter and fonts-sora.
# INTER_DIR and SORA_DIR override the font folders.
set -eu

[ $# -eq 1 ] || { echo "usage: build-theme.sh <outdir>" >&2; exit 2; }
out=$1
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
src=$here/pikko
inter_dir=${INTER_DIR:-/usr/share/fonts/opentype/inter}
sora_dir=${SORA_DIR:-/usr/share/fonts/opentype/sora}
range=0x20-0x24F,0x2022-0x2022,0x2026-0x2026

command -v grub-mkfont >/dev/null 2>&1 || { echo "grub-mkfont not found (install grub-common)" >&2; exit 1; }
for f in "$inter_dir/Inter-Regular.otf" "$sora_dir/Sora-Regular.otf" "$sora_dir/Sora-SemiBold.otf"; do
  [ -f "$f" ] || { echo "missing font: $f (install fonts-inter and fonts-sora)" >&2; exit 1; }
done

rm -rf "$out"
mkdir -p "$out/icons"
cp "$src/theme.txt" "$src/background.png" "$src/logo.png" "$out/"
cp "$src"/select_*.png "$out/"
cp "$src"/icons/*.png "$out/icons/"

# Fonts. The family name set here is what theme.txt asks for.
grub-mkfont -n Inter -s 16 -r "$range" -o "$out/inter-regular-16.pf2" "$inter_dir/Inter-Regular.otf"
grub-mkfont -n Sora -s 28 -r "$range" -o "$out/sora-regular-28.pf2" "$sora_dir/Sora-Regular.otf"
grub-mkfont -n Sora -s 28 -r "$range" -b -o "$out/sora-bold-28.pf2" "$sora_dir/Sora-SemiBold.otf"

# Both families are under the SIL Open Font Licence 1.1; ship the texts.
for pair in "inter:Inter" "sora:Sora"; do
  d=${pair%%:*}; n=${pair##*:}
  c=/usr/share/doc/fonts-$d/copyright
  [ -f "$c" ] || c=$here/licences/$n-OFL.txt
  [ -f "$c" ] || { echo "no licence text for $n" >&2; exit 1; }
  cp "$c" "$out/LICENSE-$n.txt"
done
echo "built $out"
