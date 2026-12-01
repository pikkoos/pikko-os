#!/bin/sh
# Checks that release.yml fails closed: a tag that doesn't match the version
# stops the run, and nothing is published as Latest without a clear verdict.
# Run from anywhere: sh core/packaging/release/workflow-test.sh
set -eu
root=$(cd "$(dirname "$0")/../../.." && pwd)
wf="$root/.github/workflows/release.yml"
phase="$root/.github/workflows/phase.yml"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*"; exit 1; }

# 1. Every run step uses bash with -eo pipefail (GitHub's "shell: bash").
awk '/^defaults:/ { d = 1; next } d && /^  run:/ { r = 1; next } d && r && /^    shell: bash[ \t]*$/ { ok = 1 } /^[a-z]/ { d = 0; r = 0 } END { exit !ok }' "$wf" \
    || fail "release.yml has no top-level defaults.run.shell: bash"

# 2. The tag check step, run exactly as written, stops on a mismatch and
#    writes no outputs; on a match it writes version and prerelease.
cmd=$(awk '/^      - id: check[ \t]*$/ { f = 1; next } f && /^        run: / { sub(/^        run: /, ""); print; exit }' "$wf")
[ -n "$cmd" ] || fail "no single-line run for the 'check' step"
version=$(sh "$root/core/packaging/release/check-tag.sh" "v$(awk -F'"' '/^\[workspace.package\]/ { p = 1 } p && /^version/ { print $2; exit }' "$root/core/Cargo.toml")" "$root/core/Cargo.toml" | sed -n 's/^version=//p')
run_step() {
    : > "$work/out"
    (cd "$root" && GITHUB_REF_NAME=$1 GITHUB_OUTPUT="$work/out" RUNNER_TEMP="$work" bash -e -o pipefail -c "$cmd") >/dev/null 2>&1
}
if run_step v999.0.0; then fail "a mismatched tag passed the check step"; fi
[ ! -s "$work/out" ] || fail "a mismatched tag still wrote outputs: $(cat "$work/out")"
run_step "v$version" || fail "the matching tag v$version failed the check step"
if ! grep -qx "version=$version" "$work/out" || ! grep -qx "prerelease=false" "$work/out"; then
    fail "outputs: $(cat "$work/out")"
fi

# 3. Jobs that publish only run with a version from the check.
for job in publish bump-tap; do
    awk -v job="  $job:" '$0 == job { f = 1; next } f && /^  [a-z]/ { exit } f && /^    if: .*needs\.version\.outputs\.version != '\'''\''/ { ok = 1 } END { exit !ok }' "$wf" \
        || fail "job $job is not guarded by needs.version.outputs.version != ''"
done

# 4. The release kind comes from release-kind.sh, which refuses anything unclear.
# shellcheck disable=SC2016 # the literal text of the workflow step
grep -q 'sh core/packaging/release/release-kind.sh "$PRERELEASE"' "$wf" || fail "attach step does not use release-kind.sh"
kind="$root/core/packaging/release/release-kind.sh"
[ "$(sh "$kind" false)" = "--latest" ] || fail "false should give --latest"
[ "$(sh "$kind" true)" = "--prerelease" ] || fail "true should give --prerelease"
for bad in "" TRUE yes 0 "false "; do
    if sh "$kind" "$bad" >/dev/null 2>&1; then fail "release-kind accepted '$bad'"; fi
done
# 5. Phased roll-out (Task 14). One Pages writer at a time: release.yml's deploy
#    job and phase.yml share one concurrency group that never cancels a run.
pages_group() { # file -> "<group> <cancel-in-progress>" of the first job-level concurrency block
    awk '/^    concurrency:/ { c = 1; next } c && /^      group: / { g = $2 } c && /^      cancel-in-progress: / { x = $2 } c && /^    [a-z-]/ { c = 0 } /^  [a-z]/ { if (g != "") exit } END { print g, x }' "$1"
}
[ -f "$phase" ] || fail "phase.yml does not exist"
rg=$(pages_group "$wf")
pg=$(pages_group "$phase")
[ "$rg" = "pikko-pages false" ] || fail "release.yml deploy job concurrency is '$rg', wanted 'pikko-pages false'"
[ "$pg" = "$rg" ] || fail "phase.yml concurrency '$pg' differs from release.yml '$rg'"
# the concurrency block belongs to the job that deploys Pages
awk '/^  [a-z]/ { job = $1 } /^    concurrency:/ { cj = job } /uses: actions\/deploy-pages/ { dj = job } END { exit !(cj != "" && cj == dj) }' "$wf" || fail "release.yml: the concurrency group is not on the deploy job"
awk '/^  [a-z]/ { job = $1 } /^    concurrency:/ { cj = job } /uses: actions\/deploy-pages/ { dj = job } END { exit !(cj != "" && cj == dj) }' "$phase" || fail "phase.yml: the concurrency group is not on the deploy job"

# 6. Both workflows build the site with the shared script, verify it before
#    deploying, and the verify step comes first in the file.
for f in "$wf" "$phase"; do
    grep -q 'sh core/packaging/release/build-apt-site.sh ' "$f" || fail "$(basename "$f") does not use build-apt-site.sh"
    grep -q 'sh core/packaging/release/verify-apt-site.sh ' "$f" || fail "$(basename "$f") does not verify the site"
    if grep -q 'apt-ftparchive' "$f"; then fail "$(basename "$f") builds the repository inline instead of build-apt-site.sh"; fi
    v=$(grep -n 'verify-apt-site.sh ' "$f" | head -n 1 | cut -d: -f1)
    d=$(grep -n 'uses: actions/deploy-pages' "$f" | head -n 1 | cut -d: -f1)
    [ -n "$v" ] || fail "$(basename "$f"): no verify step"
    [ -n "$d" ] || fail "$(basename "$f"): no deploy step"
    [ "$v" -lt "$d" ] || fail "$(basename "$f"): the site is not verified before deploy-pages"
done
# shellcheck disable=SC2016 # the literal text of the workflow
grep -q 'PIKKO_APT_SIGNING_KEY: ${{ secrets.PIKKO_APT_SIGNING_KEY }}' "$phase" || fail "phase.yml does not pass the signing key to the build"
grep -q -- '--require-version' "$phase" || fail "phase.yml does not require the newest release in the pool"

# 7. phase.yml: daily 03:30 UTC plus manual runs, bash -eo pipefail, full
#    releases only, and it never builds code.
grep -q "^    - cron: '30 3 \* \* \*'" "$phase" || fail "phase.yml is not scheduled daily at 03:30 UTC"
grep -q '^  workflow_dispatch:' "$phase" || fail "phase.yml has no workflow_dispatch"
awk '/^defaults:/ { d = 1; next } d && /^  run:/ { r = 1; next } d && r && /^    shell: bash[ \t]*$/ { ok = 1 } /^[a-z]/ { d = 0; r = 0 } END { exit !ok }' "$phase" \
    || fail "phase.yml has no top-level defaults.run.shell: bash"
grep -q -- '--exclude-pre-releases' "$phase" || fail "phase.yml does not exclude pre-releases"
grep -q -- '--exclude-drafts' "$phase" || fail "phase.yml does not exclude drafts"
if grep -Eq 'cargo|docker|rustup|rust-toolchain|dpkg-buildpackage|make ' "$phase"; then fail "phase.yml builds code"; fi
if grep -q 'push:' "$phase"; then fail "phase.yml runs on push"; fi
echo "WORKFLOW TEST OK"
