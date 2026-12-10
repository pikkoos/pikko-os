#!/usr/bin/env bash
# Runs a command from this checkout on Pikko's test box (an Ubuntu computer set up
# with tools/box-setup.sh) over SSH, instead of on this machine.
#   tools/box-run.sh [--fetch] -- COMMAND...
#   e.g. tools/box-run.sh -- desktop/docker/rig-run.sh desktop/docker/session-tests/run.sh lock
#
# The working tree (committed or not) is copied with rsync to ~/pikko-box/<checkout
# name> on the box; build output, node_modules and caches stay on the box between
# runs, so only changed files travel. The command runs from the repository root
# there, one run at a time (a second run waits), and its output streams back.
# --fetch copies test-artifacts/ back here afterwards. Exits with the command's status.
#
# Environment: PIKKO_BOX, the SSH destination (default "pikko-box": a Host entry
# in ~/.ssh/config, e.g.  Host pikko-box / HostName <name>.local / User <you>).
set -euo pipefail

# Remote paths are built here on purpose (DEST is local; ~ expands on the box).
# shellcheck disable=SC2029
BOX="${PIKKO_BOX:-pikko-box}"
FETCH=0
while [ $# -gt 0 ]; do
  case "$1" in
    --fetch) FETCH=1; shift ;;
    --) shift; break ;;
    *) break ;;
  esac
done
[ $# -gt 0 ] || { sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }

ROOT="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
NAME="$(basename "$ROOT")"
DEST="pikko-box/$NAME"

ssh -o BatchMode=yes -o ConnectTimeout=10 "$BOX" true 2>/dev/null ||
  { echo "box-run: can't reach '$BOX' over SSH with a key (is it on, and set up with tools/box-setup.sh?)" >&2; exit 3; }

# Never sync under a running job (bash reads its script as it goes): wait for the
# box's lock first. (A job starting in the moment between is the only gap.)
if ! ssh "$BOX" "mkdir -p ~/pikko-box && flock -n ~/pikko-box/.lock true"; then
  echo "==> $BOX is busy with another run; waiting for it to finish"
  ssh "$BOX" "flock ~/pikko-box/.lock true"
fi
echo "==> sync $NAME to $BOX:~/$DEST"
ssh "$BOX" "mkdir -p ~/$DEST"
# Build output and dependencies are the box's own (different OS); never sent, never deleted.
# Whatever .gitignore ignores is skipped too, and so kept on the box (build
# output the containers write as root can't be deleted by the sync anyway).
rsync -az --delete --filter=':- .gitignore' \
  --exclude '/.git' --exclude 'target/' --exclude 'node_modules/' \
  --exclude '/test-artifacts/' --exclude '/os/target/' --exclude '/os/pikko-labwc/out/' --exclude '.DS_Store' \
  --filter 'P /.git' --filter 'P target/' --filter 'P node_modules/' --filter 'P /test-artifacts/' --filter 'P /os/target/' --filter 'P /os/pikko-labwc/out/' \
  "$ROOT/" "$BOX:$DEST/"
# Scripts that ask git (the generated-file checks, no-attribution's origin/main..HEAD)
# get a real repository on the box: its own clone from GitHub, set to this checkout's
# commit without touching the synced files, so `git diff` there shows exactly what is
# uncommitted here. A commit not pushed yet leaves the box's git where it was (warned).
HEAD_SHA="$(git -C "$ROOT" rev-parse HEAD)"
URL="$(git -C "$ROOT" remote get-url origin | sed -E 's#^git@github.com:#https://github.com/#')"
echo "$HEAD_SHA" | ssh "$BOX" "cat > ~/$DEST/.box-head"
ssh "$BOX" "cd ~/$DEST && { [ -d .git ] || { git init -q && git remote add origin $(printf '%q' "$URL"); }; } &&
  { grep -qx .box-head .git/info/exclude 2>/dev/null || echo .box-head >> .git/info/exclude; } &&
  git fetch -q origin main && git update-ref refs/remotes/origin/main FETCH_HEAD &&
  if git fetch -q origin $HEAD_SHA 2>/dev/null; then git reset -q $HEAD_SHA; else
    echo 'box-run: note: $HEAD_SHA is not on GitHub yet; git on the box is at an older commit' >&2; fi"

printf -v CMD '%q ' "$@"
echo "==> run on $BOX: $CMD"
status=0
# flock: one run at a time on the box; -t so Ctrl-C here stops the run there.
TTY=(); [ -t 0 ] && TTY=(-t)
ssh ${TTY[@]+"${TTY[@]}"} "$BOX" "cd ~/$DEST && flock ~/pikko-box/.lock bash -lc $(printf '%q' "$CMD")" || status=$?

if [ "$FETCH" = 1 ]; then
  echo "==> fetch test-artifacts/"
  mkdir -p "$ROOT/test-artifacts"
  rsync -az "$BOX:$DEST/test-artifacts/" "$ROOT/test-artifacts/" 2>/dev/null || true
fi
exit "$status"
