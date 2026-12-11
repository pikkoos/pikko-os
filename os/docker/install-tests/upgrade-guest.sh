#!/bin/bash
# The test driver that runs INSIDE an installed Pikko OS for the upgrade scenario of
# os/docker/install-tests/t_e2e.sh. Never part of the image: the host hands it in as an SMBIOS
# credential with a one-unit systemd unit, like e2e-guest.sh. It keeps no state of its own:
# each start reads where the machine is, so the three starts are
#   1. on the installed root (@), no saved versions yet: check Settings' commands (config,
#      set-mode, set-window), make a newer pikko-os in a local apt site with Pikko's origin,
#      then the real overnight step (`pikko-snapup prepare`) and restart;
#   2. on the new root: the newer pikko-os is there, the history says it was made from @;
#      then "go back" (`pikko-snapup rollback @`, what Settings runs) and restart;
#   3. back on @ with a saved version: the older pikko-os is back. DONE, power off.
# Lines for the host start with "PIKKO UPG ". Test only; nothing here is a secret.
set -u
say() { echo "PIKKO UPG $*" >/dev/ttyS0 2>/dev/null || true; echo "PIKKO UPG $*"; }
P=pikko-os
REPO=/srv/pikko-upgrade-test
MARK=/usr/share/pikko/upgrade-e2e-marker

running() {
  local r
  r="$(tr ' ' '\n' </proc/cmdline | sed -n 's/^pikko\.root=//p' | head -n 1)"
  echo "${r:-@}"
}
version() { dpkg-query -W -f='${Version}' "$P" 2>/dev/null; }
saved_count() { pikko-snapup list --json | python3 -c 'import json,sys; print(len(json.load(sys.stdin)))'; }

# Prints one field of the status document, or of a saved version's row.
status_field() { pikko-snapup status --json | python3 -c "import json,sys; d=json.load(sys.stdin); print(d.get('$1') if not isinstance(d.get('$1'), dict) else d['$1'].get('id',''))"; }
row_from() { pikko-snapup list --json | python3 -c "import json,sys; print(next((r.get('from','') for r in json.load(sys.stdin) if r['id']=='$1'), 'NOROW'))"; }
config_field() { pikko-snapup config --json | python3 -c "import json,sys; print(json.load(sys.stdin)['$1'])"; }

# A newer pikko-os with the same files, scripts and relations, plus the marker file.
make_newer() {
  local v nv root deb conff
  v="$(version)"
  nv="$v+upg1"
  root="$REPO/build"
  rm -rf "$REPO" && mkdir -p "$root/DEBIAN" "$REPO/repo"
  dpkg -L "$P" | while IFS= read -r f; do
    if [ -L "$f" ] || [ -f "$f" ]; then cp -a --parents "$f" "$root"; fi
  done
  # The control fields without the installed-only ones (Conffiles has continuation lines).
  dpkg-query -s "$P" | awk '
    /^[A-Za-z-]+:/ { skip = ($1 == "Status:" || $1 == "Installed-Size:" || $1 == "Conffiles:") }
    !skip' | sed "s/^Version: .*/Version: $nv/" >"$root/DEBIAN/control"
  for conff in /var/lib/dpkg/info/"$P".conffiles /var/lib/dpkg/info/"$P":*.conffiles; do
    [ -f "$conff" ] && cp "$conff" "$root/DEBIAN/conffiles"
  done
  for s in preinst postinst prerm postrm; do
    for f in /var/lib/dpkg/info/"$P".$s /var/lib/dpkg/info/"$P":*.$s; do
      [ -f "$f" ] && cp -a "$f" "$root/DEBIAN/$s"
    done
  done
  mkdir -p "$root$(dirname "$MARK")"
  echo "$nv" >"$root$MARK"
  deb="$REPO/repo/${P}_${nv}_all.deb"
  dpkg-deb -b --root-owner-group "$root" "$deb" >/dev/null || return 1
  # A flat repository with Pikko's origin, so the overnight rule (origin=Pikko,codename=stable)
  # takes it. No apt-ftparchive on the image: the index is written here.
  (
    cd "$REPO/repo" || exit 1
    dpkg-deb -f "$(basename "$deb")" >Packages
    {
      echo "Filename: ./$(basename "$deb")"
      echo "Size: $(stat -c %s "$(basename "$deb")")"
      echo "SHA256: $(sha256sum "$(basename "$deb")" | cut -d' ' -f1)"
      echo
    } >>Packages
    {
      echo "Origin: Pikko"
      echo "Label: Pikko"
      echo "Suite: stable"
      echo "Codename: stable"
      echo "Date: $(date -Ru)"
      echo "SHA256:"
      echo " $(sha256sum Packages | cut -d' ' -f1) $(stat -c %s Packages) Packages"
    } >Release
  ) || return 1
  cat >/etc/apt/sources.list.d/pikko-upgrade-test.sources <<EOF
Types: deb
URIs: file:$REPO/repo
Suites: ./
Trusted: yes
EOF
  echo "$nv"
}

# The new root is confirmed by pikko-boot-ok.service once the sign-in screen is stable. A
# headless VM may never show one; the guard would then go back after 5 minutes, so confirm
# here in time and say which way it went.
confirm_start() {
  local n=0
  while [ "$n" -lt 200 ]; do
    if [ "$(systemctl show -p Result --value pikko-boot-ok.service)" = success ] &&
      [ "$(systemctl show -p ActiveState --value pikko-boot-ok.service)" != activating ] &&
      [ "$(systemctl show -p ExecMainStatus --value pikko-boot-ok.service)" = 0 ] &&
      [ -n "$(systemctl show -p ExecMainExitTimestamp --value pikko-boot-ok.service)" ]; then
      say "BOOTOK service"
      return 0
    fi
    sleep 2
    n=$((n + 2))
  done
  pikko-snapup confirm && say "BOOTOK driver" || say "BOOTOK failed"
}

main() {
  local r
  r="$(running)"
  say "START root=$r version=$(version) saved=$(saved_count)"
  if [ "$r" = @ ] && [ "$(saved_count)" = 0 ]; then
    say "SAFETY $(status_field safety)"
    # What Settings runs (as root here; Settings goes through pkexec).
    pikko-snapup set-mode tell-me-first && say "SETMODE rc=0 mode=$(config_field mode)"
    pikko-snapup set-window 2 4 && say "SETWINDOW rc=0 window=$(config_field window_start_hour)-$(config_field window_end_hour)"
    pikko-snapup set-window 5 5 2>/dev/null
    say "BADWINDOW rc=$? window=$(config_field window_start_hour)-$(config_field window_end_hour)"
    pikko-snapup set-mode automatic && pikko-snapup set-window 1 5
    local nv
    nv="$(make_newer)" || { say "FAIL could not make the newer package"; say "DONE"; systemctl poweroff; return; }
    say "NEWER $nv"
    local out rc
    out="$(pikko-snapup prepare 2>&1)"
    rc=$?
    say "PREPARE rc=$rc $(echo "$out" | tail -n 1)"
    say "WAITING $(status_field prepared)"
    say "RUNNING-UNCHANGED version=$(version)"
    sync
    systemctl reboot
  elif [ "$r" != @ ]; then
    confirm_start
    say "NEW root=$r version=$(version) marker=$([ -f "$MARK" ] && cat "$MARK" || echo none)"
    say "FROM $(row_from "$r")"
    local out rc
    out="$(pikko-snapup rollback @ 2>&1)"
    rc=$?
    say "ROLLBACK rc=$rc $(echo "$out" | tail -n 1)"
    sync
    systemctl reboot
  else
    say "BACK root=$r version=$(version) marker=$([ -f "$MARK" ] && echo present || echo none)"
    say "DONE"
    sync
    systemctl poweroff
  fi
}

main
