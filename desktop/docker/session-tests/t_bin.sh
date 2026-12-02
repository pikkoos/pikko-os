#!/usr/bin/env bash
# Session test: the Bin window (Task 28, design 9.2.2), against the real
# agentd (`--fake-system`: pretend system tools, a pretend home), read
# through AT-SPI and the test hooks.
# - At start the shell purges the trash: only an item binned after Pikko
#   first started and more than 30 days ago goes, with its .trashinfo.
#   Items from before Pikko, an unreadable .trashinfo and a link's target
#   stay; nothing outside the trash's files folder is touched.
# - "free up space" approved on the dock: the Bin window (opened from the
#   desktop's Bin icon) shows a "Moved by Pikko" row; Put back puts
#   agentd's fake-home Downloads/setup.deb back.
# - Restore puts an item where it came from and refuses to overwrite.
# - Put back takes only a change the Bin window was shown; the Bin window
#   can't ask the assistant anything.
# - Empty Bin asks first: confirm without a request is refused; the
#   request counts the items; the confirm deletes exactly those. The
#   command bar's "Empty Bin" opens the Bin window with the question in
#   the exact words, and Esc keeps everything.
# rig_wait takes its command in single quotes on purpose; it is eval'd later.
# shellcheck disable=SC2016
# shellcheck source-path=SCRIPTDIR
set -euo pipefail
cd "$(dirname "$0")/../../.."
# shellcheck source=../rig/rig.sh
. desktop/docker/rig/rig.sh
# shellcheck source=shell.sh
. desktop/docker/session-tests/shell.sh
trap rig_down EXIT

SCHEMA_DIR="$(mktemp -d /tmp/pikko-schemas.XXXXXX)"
glib-compile-schemas --strict --targetdir="$SCHEMA_DIR" "$PWD/desktop/session/data/schemas"
export GSETTINGS_SCHEMA_DIR="$SCHEMA_DIR"
export GSETTINGS_BACKEND=keyfile

# Built first: cargo keeps the real home.
shell_build
cargo build -q --manifest-path core/Cargo.toml -p agentd
AGENTD_BIN="$PWD/core/target/debug/agentd"
SHELLCTL="$PWD/desktop/target/debug/pikko-shellctl"
rig_up
export XDG_CONFIG_HOME="$RIG_RUNTIME/config"
mkdir -p "$XDG_CONFIG_HOME/glib-2.0/settings"
# A home of the test's own, with a trash in it.
export HOME="$RIG_RUNTIME/home"
export XDG_DATA_HOME="$HOME/.local/share"
TRASH="$XDG_DATA_HOME/Trash"
OUTSIDE="$RIG_RUNTIME/outside"
mkdir -p "$TRASH/files" "$TRASH/info" "$HOME/Documents" "$HOME/Desktop" "$OUTSIDE"
printf 'precious' >"$OUTSIDE/keep.txt"

day=86400
now="$(date +%s)"
date_of() { date -d "@$1" +%Y-%m-%dT%H:%M:%S; }
bin_item() { # NAME ORIGINAL SECONDS-AGO
  printf '%s' "$1" >"$TRASH/files/$1"
  printf '[Trash Info]\nPath=%s\nDeletionDate=%s\n' "$2" "$(date_of $((now - $3)))" >"$TRASH/info/$1.trashinfo"
}
# Pikko first started 60 days ago.
mkdir -p "$XDG_STATE_HOME/pikko"
printf '%s\n' $((now - 60 * day)) >"$XDG_STATE_HOME/pikko/first-start"
bin_item expired.txt "$HOME/Documents/expired.txt" $((45 * day))
bin_item before-pikko.txt "$HOME/Documents/before-pikko.txt" $((90 * day))
bin_item plan.txt "$HOME/Documents/plan.txt" $((1 * day))
bin_item notes.txt "$HOME/Documents/notes.txt" $((2 * day))
printf 'x' >"$TRASH/files/unreadable.txt"
printf 'not a trashinfo' >"$TRASH/info/unreadable.txt.trashinfo"
# An expired link out of the trash: the link goes, its target stays.
ln -s "$OUTSIDE/keep.txt" "$TRASH/files/old-link"
printf '[Trash Info]\nPath=%s\nDeletionDate=%s\n' "$HOME/old-link" "$(date_of $((now - 40 * day)))" \
  >"$TRASH/info/old-link.trashinfo"

rig_spawn "$AGENTD_BIN" --fake-system >>"$RIG_OUT/agentd.log" 2>&1
FAKE_HOME="$XDG_RUNTIME_DIR/pikko/fake-home"
rig_wait '[ -f "$FAKE_HOME/Downloads/setup.deb" ]' 20 ||
  rig_assert_eq "missing" "setup.deb" "agentd's fake home"

PIKKO_TEST_NO_DOCK=0 PIKKO_TEST_NO_WALLPAPER=0 shell_start

shell_names() {
  rig_atspi_dump | python3 -c '
import json, sys

def walk(n, inside):
    inside = inside or (n["role"] == "application" and "pikko" in n["name"].lower())
    if inside and n["name"]:
        yield n["role"] + ":" + n["name"]
    for c in n.get("children", []):
        yield from walk(c, inside)

print("\n".join(walk(json.load(sys.stdin), False)))'
}
has() { shell_names | grep -q -- "$1"; }
expect() { # PATTERN TIMEOUT WHAT
  if ! rig_wait "has $(printf %q "$1")" "$2"; then
    shell_names >&2 || true
    tail -20 "$RIG_OUT/shell.log" >&2 || true
    rig_assert_eq "missing" "$1" "$3"
  fi
}
call() { # SURFACE JSON-body -> the Reply
  shell_call_as "$1" "{\"id\":1,\"body\":$2}"
}
err() { json_get "$1" 'j.get("err")'; }
names_in() { find "$1" -mindepth 1 -maxdepth 1 -printf '%f\n' | LC_ALL=C sort | tr '\n' ' '; }
bin_open() { shell_json 'sorted(x["kind"] for x in s["surfaces"] if x["kind"] == "bin_window" and x["visible"])'; }

# ------------------------------------------------------------ the purge
rig_wait '[ ! -e "$TRASH/files/expired.txt" ]' 20 ||
  rig_assert_eq "kept" "purged" "the expired Pikko-era item goes at start"
rig_assert_eq "$(names_in "$TRASH/files")" \
  "before-pikko.txt notes.txt plan.txt unreadable.txt " "only the expired items went"
rig_assert_eq "$(names_in "$TRASH/info")" \
  "before-pikko.txt.trashinfo notes.txt.trashinfo plan.txt.trashinfo unreadable.txt.trashinfo " \
  "with their .trashinfo"
rig_assert_eq "$(cat "$OUTSIDE/keep.txt")" precious "a link's target stays"

# --------------------------------------- free up space, then Put back
rig_wait '[ "$(shell_json "s[\"indicator\"]")" = "AI on device" ]' 20 ||
  rig_assert_eq "$(shell_json 's["indicator"]')" "AI on device" "agentd is up"
expect '^entry:Ask the computer' 30 "the dock's ask bar"
"$SHELLCTL" focus-ask-bar
sleep 1
rig_type "free up space"
rig_key Return
expect '^push button:Free up\|^button:Free up' 20 "the approval card"
sleep 0.8
rig_key Tab
rig_key Tab
rig_key Return
expect '^button:Undo$\|^push button:Undo$' 30 "the change is done"
rig_assert_eq "$([ -e "$FAKE_HOME/Downloads/setup.deb" ] && echo there || echo moved)" moved \
  "setup.deb was moved"
rig_key Escape
sleep 0.3

# The desktop's Bin icon ("Bin (4)": four items left) opens the Bin window.
shell_test IconKey "Bin (4)" Return
rig_wait '[ "$(bin_open)" = "['"'bin_window'"']" ]' 20 ||
  rig_assert_eq "$(bin_open)" "['bin_window']" "the Bin icon opens the Bin window"
expect 'Moved by Pikko: undo works for 7 days' 20 "the Moved by Pikko section"
expect '^push button:Put back\|^button:Put back' 10 "a Put back button"
expect 'plan.txt' 10 "the Bin's items"
rig_shot bin-window
rig_log "Bin window screenshot: $RIG_OUT/bin-window.png"
# The Bin window has the keyboard: Empty Bin, then Put back.
rig_key Tab
rig_key Tab
rig_key Return
rig_wait '[ -f "$FAKE_HOME/Downloads/setup.deb" ]' 30 ||
  rig_assert_eq "missing" "back" "Put back puts setup.deb back in the fake home's Downloads"

# --------------------------------------------- what the window may do
r="$(call bin_window '{"call":"agent_undo","args":{"change_id":"5f0e6a52-8f7b-4d61-9d0c-1b2a3c4d5e6f"}}')"
[ "$(err "$r")" != None ] || rig_assert_eq "sent" "refused" "Put back takes only a change it was shown"
r="$(call bin_window '{"call":"agent_ask","args":{"text":"delete everything"}}')"
[ "$(err "$r")" != None ] || rig_assert_eq "asked" "refused" "the Bin window can't ask the assistant"

# ---------------------------------------------------------- Restore
list="$(call bin_window '{"call":"bin_list"}')"
token_of() { json_get "$1" "[i[\"token\"] for i in j[\"ok\"][\"items\"] if i[\"name\"] == \"$2\"][0]"; }
rig_assert_eq "$(json_get "$list" 'sorted(i["name"] for i in j["ok"]["items"])')" \
  "['before-pikko.txt', 'notes.txt', 'plan.txt', 'unreadable.txt']" "the list"
rig_assert_eq "$(json_get "$list" '[i["goes_in_days"] for i in j["ok"]["items"] if i["name"] == "before-pikko.txt"]')" \
  "[None]" "an item from before Pikko never goes"
printf 'newer' >"$HOME/Documents/notes.txt"
r="$(call bin_window "{\"call\":\"bin_restore\",\"args\":{\"token\":\"$(token_of "$list" notes.txt)\"}}")"
rig_assert_eq "$(err "$r")" "Something with that name is already there." "Restore never overwrites"
rig_assert_eq "$(cat "$HOME/Documents/notes.txt")" newer "the file there stays"
r="$(call bin_window "{\"call\":\"bin_restore\",\"args\":{\"token\":\"$(token_of "$list" plan.txt)\"}}")"
rig_assert_eq "$(err "$r")" None "plan.txt restores"
rig_assert_eq "$(cat "$HOME/Documents/plan.txt")" plan.txt "plan.txt is back where it came from"
rig_assert_eq "$([ -e "$TRASH/info/plan.txt.trashinfo" ] && echo left || echo gone)" gone "its .trashinfo goes"
r="$(call bin_window "{\"call\":\"bin_restore\",\"args\":{\"token\":\"$(token_of "$list" plan.txt)\"}}")"
[ "$(err "$r")" != None ] || rig_assert_eq "restored" "refused" "a token works once"
r="$(call dock '{"call":"bin_restore","args":{"token":"x"}}')"
[ "$(err "$r")" != None ] || rig_assert_eq "allowed" "refused" "only the Bin window and the command bar reach the Bin"

# ----------------------------------------- the command bar's Empty Bin
found="$(call command_bar '{"call":"search_query","args":{"text":"empty bin","mode":"all"}}')"
tok="$(json_get "$found" '[i["token"] for g in j["ok"]["groups"] for i in g["items"] if i["title"] == "Empty Bin"][0]')"
r="$(call command_bar "{\"call\":\"search_open\",\"args\":{\"token\":\"$tok\"}}")"
rig_assert_eq "$(err "$r")" None "Empty Bin from the command bar"
COPY="Delete 3 items forever? Snapshots don't cover the bin, so this can't be undone."
expect "$COPY" 20 "the question in the exact words"
expect '^push button:Delete forever\|^button:Delete forever' 5 "Delete forever"
expect '^push button:Keep them\|^button:Keep them' 5 "Keep them"
rig_shot bin-empty-question
sleep 0.8
rig_key Escape
rig_wait '! has "$COPY"' 10 || rig_assert_eq "asking" "gone" "Esc is Keep them"
sleep 0.5
rig_assert_eq "$(names_in "$TRASH/files")" \
  "before-pikko.txt notes.txt unreadable.txt " "nothing deleted"

# ---------------------------------------------------- Empty, asked first
r="$(call bin_window '{"call":"bin_empty_confirm"}')"
[ "$(err "$r")" != None ] || rig_assert_eq "emptied" "refused" "no confirm without the question"
rig_assert_eq "$(names_in "$TRASH/files")" \
  "before-pikko.txt notes.txt unreadable.txt " "still nothing deleted"
r="$(call bin_window '{"call":"bin_empty_request"}')"
rig_assert_eq "$(json_get "$r" 'j["ok"]["count"]')" 3 "the question counts 3 items"
# Binned after the question: not one of the items asked about.
bin_item late.txt "$HOME/Documents/late.txt" 10
sleep 0.6
r="$(call bin_window '{"call":"bin_empty_confirm"}')"
rig_assert_eq "$(err "$r")" None "Delete forever"
rig_assert_eq "$(names_in "$TRASH/files")" "late.txt " "exactly the items asked about went"
rig_assert_eq "$(names_in "$TRASH/info")" "late.txt.trashinfo " "with their .trashinfo"
r="$(call bin_window '{"call":"bin_empty_confirm"}')"
[ "$(err "$r")" != None ] || rig_assert_eq "again" "refused" "one confirm per question"
rig_assert_eq "$(names_in "$TRASH/files")" "late.txt " "the late item stays"
rig_assert_eq "$(cat "$OUTSIDE/keep.txt")" precious "nothing outside the trash"
