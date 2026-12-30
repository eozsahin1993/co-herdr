#!/usr/bin/env bash
# skills/heel-watch/quiet.sh: what needs the real git, real processes, and the agent's own look at its screen. All else is in
# dashboard/src/quiet/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

quiet="$root/skills/heel-watch/quiet.sh" topic="$root/skills/heel-watch/topic.sh"
# lead <status>: the one lead, on feat/x in workspace w1.
lead() { worktree feat/x; workspace w1 "$path" feat-x; agent w1 feat-x "$1"; }
# line <todo> <status> [<pull request>]: the one line it prints.
line() { passes "$quiet"; equals "$(xargs <<<"$out")" "$1 feat-x $2${3:+ $3}"; }

read_a_done_one_with_its_pull_request() { lead "done"; pull open feat/x 42; line read "done" "#42"; }
wait_for_a_background_job() {
  lead idle; claude_screen w1 "" "⏵⏵ auto mode on · 2 shells · ↓ to manage"
  line wait idle
}

# turn <JSON>: what its hook wrote down.
turn() { mkdir -p "$repo/.git/worktrees/feat-x/turns"; jq -nc --argjson pid $$ "{version: 1, role: \"lead\", pid: \$pid} + $1" >"$repo/.git/worktrees/feat-x/turns/feat-x.json"; }
what_the_hook_wrote_counts_and_not_the_screen() {
  lead idle; claude_screen w1 "" "⏵⏵ auto mode on · 1 shell · ↓ to manage"
  turn '{turn: {n: 2, how: "done", ended: 1, waits: []}}'; line read idle
  claude_screen w1 "" "⏵⏵ auto mode on"
  turn '{turn: {n: 2, how: "done", ended: 1, waits: [{type: "shell"}]}}'; line wait idle
  turn '{turn: {n: 2, how: "done", ended: 1, waits: [{type: "shell"}]}, handover: {state: "ready", turn: 2}}'; line read idle "handed over: ready"
  # A commit is after what it handed over.
  local at; at=$(git -C "$path" rev-parse HEAD)
  turn "{turn: {n: 2, how: \"done\", ended: 1, waits: []}, handover: {state: \"ready\", turn: 2, commit: \"$at\"}}"; line read idle "handed over: ready"
  git -C "$path" commit -q --allow-empty -m "one more"; line read idle
  # Its process is gone, or that number is another one's by now.
  turn '{turn: {n: 2, how: "done", ended: 1, waits: [{type: "shell"}]}, pid_began: "another time"}'; line read idle
}

one_that_the_user_wrote_to_is_listed_though_its_lead_is_gone() {
  lead idle; turn '{user_wrote: 90, ordered: 50, turn: {n: 2, how: "done", ended: 1, waits: [{type: "cron"}]}}'
  passes "$quiet"; has "read  feat-x"; has "the user wrote to it at"
  git -C "$path" checkout -q -b feat/part-two; passes "$quiet"; lacks gone; equals "$(wc -l <<<"$out" | xargs)" 1; git -C "$path" checkout -q feat/x
  : >"$FAKE/agents"; : >"$FAKE/workspaces"; passes "$quiet"; has "read  feat/x"; has "gone"; has "the user wrote to it at"
  # Their word that one of its branches can be merged isn't about the others.
  git -C "$path" checkout -q feat/part-two; "$topic" feat/x merge "merge it" >/dev/null; passes "$quiet"; has "read  feat/part-two"; lacks "feat/x "
  turn '{user_wrote: 90, ordered: 95}'; passes "$quiet"; equals "$out" ""
}

text_about_shells_on_the_screen_is_no_background_job() {
  lead idle; claude_screen w1 '  screen w1 "2 shells still running"' "⏵⏵ auto mode on"
  line read idle
}

held_and_to_review_topics_say_so() {
  lead idle; git config branch.feat/x.coordHold true; git config branch.feat/x.coordReview you
  line read "idle on hold: the user talks with its lead the user reviews it, but nobody wrote down where they asked for that"
  "$topic" feat/x hold "until Friday" >/dev/null; "$topic" feat/x review "I want to read it" >/dev/null
  passes "$quiet"; has 'on hold: until Friday the user reviews it, as they said: "I want to read it"'
  "$topic" feat/x release >/dev/null; "$topic" feat/x merge "merge it once CI is green" >/dev/null
  passes "$quiet"; has 'the user says it can be merged: "merge it once CI is green"'
}

a_branch_is_known_by_its_name_alone() {
  # Without a commit yet, and with another one that differs only in its letters, which a Mac takes for the same file.
  lead idle; git -C "$path" checkout -q --orphan feat/new; git config branch.feat/new.coordHold true
  line read "idle on hold: the user talks with its lead"
  git branch Feat/held; git config branch.Feat/held.coordHold true
  # Of a setting that is there twice, the last one counts.
  git config branch.Feat/held.coordHoldWhy before; git config --add branch.Feat/held.coordHoldWhy "until Friday"
  passes "$quiet"; has "read  Feat/held"; has "gone     on hold: until Friday"; equals "$(wc -l <<<"$out" | xargs)" 2
  git -C "$path" checkout -q feat/x; git -C "$path" checkout -q --detach; git branch -D Feat/held >/dev/null
  passes "$quiet"; equals "$(xargs <<<"$out")" "read feat-x idle"
}

# An update removes the program of the version before while that still asks around.
what_waits_comes_below_also_if_the_program_is_gone_by_then() {
  local heel="$T/clone/dashboard/bin/heel" part
  lead "done"; worktree feat/y; "$topic" feat/y waits feat/x >/dev/null
  passes "$quiet"; has "read  feat-x"; has "still feat/y"
  mkdir -p "${heel%/*}" "$T/bin"
  for part in agents bin skills; do ln -s "$root/$part" "$T/clone/$part"; done
  source "$root/dashboard/binary.sh"; cp "$program" "$heel"
  printf '#!/bin/sh\nrm -f "%s"\nexec "%s/tests/fakes/gh" "$@"\n' "$heel" "$root" >"$T/bin/gh"; chmod +x "$T/bin/gh"
  PATH="$T/bin:$PATH" passes "$heel" quiet; has "read  feat-x"; has "still feat/y"; [[ ! -e $heel ]] || fail "it's still there"
}

what_fails_is_named() {
  touch "$FAKE/herdr-down"; exits 1 "$quiet"; has "quiet.sh: herdr workspace list: "
  cd "$T" || return; exits 128 "$quiet"; has "quiet.sh: git rev-parse: "
}

a_wrong_flag_prints_the_usage() { exits 2 "$quiet" --nonsense; has "usage: quiet.sh"; }

check read_a_done_one_with_its_pull_request
check wait_for_a_background_job
check what_the_hook_wrote_counts_and_not_the_screen
check one_that_the_user_wrote_to_is_listed_though_its_lead_is_gone
check text_about_shells_on_the_screen_is_no_background_job
check held_and_to_review_topics_say_so
check a_branch_is_known_by_its_name_alone
check what_waits_comes_below_also_if_the_program_is_gone_by_then
check what_fails_is_named
check a_wrong_flag_prints_the_usage
finish
