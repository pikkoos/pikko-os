#!/usr/bin/env bash
# Registers this test box (set up with tools/box-setup.sh) as a GitHub Actions runner
# for pikkoos/pikko-os, labelled pikko-box, used only by .github/workflows/box.yml
# (pushes to this repository's branches, manual runs, nightly; never pull requests).
#
#   bash box-runner.sh
#
# Run it ON the box as yourself; it asks for your password once (sudo).
# The registration token is put in ~/pikko-box/.runner-token beforehand from the Mac
# over SSH (it is never typed or shown); this script reads it and deletes it.
#
# The runner runs as its own system user, pikko-runner (home /opt/pikko-runner), not
# as you: it cannot read your files. It is in the docker and kvm groups, which
# amounts to administrator rights on this computer, so only trusted workflows may
# use it (the repository requires approval for every outside contributor's workflows).
# Safe to run again with a fresh token (--replace).
set -euo pipefail

REPO_URL="https://github.com/pikkoos/pikko-os"
RUNNER_USER=pikko-runner
HOME_DIR=/opt/pikko-runner
TOKEN_FILE="$HOME/pikko-box/.runner-token"

[ "$(id -u)" -ne 0 ] || { echo "box-runner: run it as yourself, not root." >&2; exit 2; }
[ -s "$TOKEN_FILE" ] || { echo "box-runner: no token at $TOKEN_FILE (it is sent from the Mac first)." >&2; exit 2; }
TOKEN="$(cat "$TOKEN_FILE")"
rm -f "$TOKEN_FILE"
command -v docker >/dev/null || { echo "box-runner: run box-setup.sh first." >&2; exit 2; }

echo "==> User $RUNNER_USER (docker, kvm)"
if ! id "$RUNNER_USER" >/dev/null 2>&1; then
  sudo useradd --system --create-home --home-dir "$HOME_DIR" --shell /usr/sbin/nologin "$RUNNER_USER"
fi
sudo usermod -aG docker,kvm "$RUNNER_USER"
sudo chmod 750 "$HOME_DIR"

echo "==> The Actions runner (latest release, checksum checked)"
api="https://api.github.com/repos/actions/runner/releases/latest"
release="$(curl -fsSL "$api")"
version="$(printf '%s' "$release" | sed -n 's/.*"tag_name": *"v\([0-9.]*\)".*/\1/p' | head -1)"
sum="$(printf '%s' "$release" | tr -d '\n' | sed -n 's/.*BEGIN SHA linux-x64 -->\([0-9a-f]\{64\}\)<!-- END SHA linux-x64.*/\1/p')"
[ -n "$version" ] && [ -n "$sum" ] || { echo "box-runner: could not read the runner release." >&2; exit 1; }
tarball="actions-runner-linux-x64-$version.tar.gz"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -o "$tmp/$tarball" "https://github.com/actions/runner/releases/download/v$version/$tarball"
echo "$sum  $tmp/$tarball" | sha256sum -c --quiet
chmod 755 "$tmp"; chmod 644 "$tmp/$tarball"
sudo -u "$RUNNER_USER" mkdir -p "$HOME_DIR/runner"
sudo -u "$RUNNER_USER" tar -xzf "$tmp/$tarball" -C "$HOME_DIR/runner"
sudo "$HOME_DIR/runner/bin/installdependencies.sh" >/dev/null

echo "==> Register (labels: pikko-box)"
if [ -f "$HOME_DIR/runner/.service" ]; then
  (cd "$HOME_DIR/runner" && sudo ./svc.sh stop >/dev/null 2>&1 || true)
fi
(cd "$HOME_DIR/runner" && sudo -u "$RUNNER_USER" ./config.sh --unattended --replace \
  --url "$REPO_URL" --token "$TOKEN" \
  --name "$(hostname)-pikko-box" --labels pikko-box --work _work >/dev/null)
unset TOKEN

echo "==> Service (starts at boot)"
(cd "$HOME_DIR/runner" && { [ -f .service ] || sudo ./svc.sh install "$RUNNER_USER" >/dev/null; } && sudo ./svc.sh start >/dev/null)
echo "Runner registered and running as $RUNNER_USER."
