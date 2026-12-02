#!/usr/bin/env bash
# Test settle step (a container has no udev): make /dev nodes for the partitions of a loop
# device from sysfs. Usage: mknod-parts.sh /dev/loopN
set -u
b="$(basename "$1")"
for d in /sys/class/block/"$b"p*; do
  [ -e "$d/dev" ] || continue
  n="$(basename "$d")"
  [ -e "/dev/$n" ] && continue
  IFS=: read -r maj min <"$d/dev"
  mknod "/dev/$n" b "$maj" "$min"
done
exit 0
