#!/usr/bin/env bash
# One-time setup of an Ubuntu (or Pikko OS) computer as Pikko's test box (see tools/box-run.sh).
# Run it ON the Ubuntu computer, as the person who will own the test runs:
#   bash box-setup.sh
# It asks for your password once (sudo). It installs the SSH server, Docker,
# QEMU/KVM with UEFI firmware and rsync; puts you in the docker and kvm
# groups; turns off SSH password sign-in once a key is in place; and makes
# ~/pikko-box, where test runs go. It opens no other port and adds no GitHub
# runner. Safe to run again.
set -euo pipefail

[ "$(id -u)" -ne 0 ] || { echo "box-setup: run it as yourself, not root (it uses sudo where needed)." >&2; exit 2; }
# Ubuntu itself, or Pikko OS (ID=pikko, ID_LIKE=ubuntu).
grep -Eq '^ID=ubuntu|^ID_LIKE=.*ubuntu' /etc/os-release || { echo "box-setup: this is for Ubuntu or Pikko OS." >&2; exit 2; }
[ "$(uname -m)" = x86_64 ] || echo "box-setup: note: not x86_64; ISO tests will be emulated and slow." >&2

echo "==> Packages (SSH server, Docker, QEMU/KVM, UEFI firmware, rsync)"
# Automatic updates or a first-boot driver install may hold apt's lock: wait for
# it (up to 20 minutes) instead of failing with "Could not get lock".
WAIT=(-o DPkg::Lock::Timeout=1200)
echo "    (if updates are installing in the background, this waits for them)"
sudo apt-get "${WAIT[@]}" update -qq
sudo DEBIAN_FRONTEND=noninteractive apt-get "${WAIT[@]}" install -y -qq \
  openssh-server docker.io docker-buildx qemu-system-x86 qemu-utils ovmf rsync git

echo "==> Groups: docker (run containers), kvm (fast VMs). Takes effect at the next sign-in."
sudo usermod -aG docker,kvm "$USER"

echo "==> Services"
sudo systemctl enable --now ssh docker

mkdir -p "$HOME/pikko-box" "$HOME/.ssh"
chmod 700 "$HOME/.ssh"
touch "$HOME/.ssh/authorized_keys"
chmod 600 "$HOME/.ssh/authorized_keys"

# Key-only SSH, but only once a key is there (else this would lock the Mac out
# before ssh-copy-id has run).
if [ -s "$HOME/.ssh/authorized_keys" ]; then
  echo "==> SSH: keys only (password sign-in off)"
  printf 'PasswordAuthentication no\nKbdInteractiveAuthentication no\nPermitRootLogin no\n' |
    sudo tee /etc/ssh/sshd_config.d/50-pikko-box.conf >/dev/null
  sudo systemctl reload ssh
else
  echo "==> SSH: password sign-in stays on until the Mac's key is added; run this script again after ssh-copy-id."
fi

if [ -e /dev/kvm ]; then echo "KVM: usable"; else echo "KVM: NOT usable (turn on virtualisation (VT-x) in the BIOS setup)"; fi
echo
echo "Done. This computer's name on the network: $(hostname).local"
echo "Sign out and back in (or reboot) so the docker and kvm groups apply."
