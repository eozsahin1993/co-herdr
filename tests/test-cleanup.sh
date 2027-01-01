#!/usr/bin/env bash
# skills/heel/cleanup.sh, which /heel cleanup runs. What counts as finished is checked in dashboard/src/sweep/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

cleanup="$root/skills/heel/cleanup.sh"
log() { cat "$HOME/.config/heel/state/app.sweep.log" 2>/dev/null; }
# lead [<branch>]: this is the lead of that topic, in the middle of its turn, in workspace w1.
lead() {
  local name=${1:-feat/x}
  worktree "$name"; workspace w1 "$path" "${name//\//-}" working; agent w1 "${name//\//-}" working
  cd "$path" || exit 1
  export HERDR_WORKSPACE_ID=w1 HERDR_PANE_ID=w1 CLEANUP_TICK=0.1
}
merged() { commit "$path"; git -C "$repo" merge -q -m merge feat/x; git -C "$repo" push -q origin main feat/x; }
# lead_is <status>: from now on. The fake agents are in the panes of their workspaces' names.
lead_is() { jq -c --arg status "$1" 'if .pane_id == "w1" then .agent_status = $status else . end' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  jq -c --arg status "$1" 'if .workspace_id == "w1" then .agent_status = $status else . end' "$FAKE/workspaces" >"$T/ws"; mv "$T/ws" "$FAKE/workspaces"; }
worker() { jq -nc --arg status "$1" '{workspace_id: "w1", pane_id: "p9", name: "feat-x-tests", agent_status: $status}' >>"$FAKE/agents"; }
# soon <command>...: waits until it's true. A minute is for a slow machine: here it takes a second or two.
soon() {
  local end=$((SECONDS + 60)); cd "$T" || exit 1
  while (( SECONDS < end )); do "$@" >/dev/null 2>&1 && return; sleep 0.1; done
  fail "never came true: $*" "log: $(log)" "calls: $(cat "$FAKE/calls")"
}
logged() { [[ $(log) == *"$1"* ]]; }
# stays_and_says <why>: herdr shows it after it's in the log, and that is the last thing the waiting process does.
stays_and_says() { soon logged "$1"; soon shown "$1"; called "herdr notification show feat-x wasn't cleaned up"; stays; }
shown() { grep -qF -- "$1" "$FAKE/calls"; }
stays() { [[ -e $T/worktrees/feat-x ]] || fail "it's gone" "$(log)"; not_called "worktree remove"; }
# The log is there from when something waits. Looking for the process would find that of another check, too.
nothing_waits() { [[ ! -e $HOME/.config/heel/state/app.sweep.log ]] || fail "something waits to remove it" "$(log)"; }
state() { sed -n 's/^state: //p' <<<"$out"; }

a_finished_topic_goes_once_its_leads_turn_is_over() {
  lead; merged
  passes "$cleanup"
  has "feat-x: done (all in main)"; has "as soon as your turn is over"
  sleep 1; stays
  lead_is idle
  soon logged "w1 feat-x: removed, local branch deleted, remote branch deleted"
  [[ ! -e $path ]] || fail "the worktree is still there"
  ! git -C "$repo" show-ref --verify --quiet refs/heads/feat/x || fail "the branch is still there"
}

it_stays_if_the_lead_goes_on_or_something_opens_meanwhile() {
  lead; merged
  # The lead goes on right after the first look that finds it idle.
  mkdir "$T/bin"; touch "$T/goes-on"
  cat >"$T/bin/herdr" <<HERDR
#!/bin/bash
said=\$("$root/tests/fakes/herdr" "\$@") || exit
echo "\$said"
if [[ "\$1 \$2" == "agent list" && \$said == *'"idle"'* && -e "$T/goes-on" ]]; then
  rm "$T/goes-on"; sed 's/"idle"/"working"/' "$FAKE/agents" >"$T/works"; mv "$T/works" "$FAKE/agents"
fi
HERDR
  chmod +x "$T/bin/herdr"; PATH="$T/bin:$PATH"
  passes "$cleanup"; lead_is idle
  stays_and_says "its lead went on after /heel cleanup"
  [[ ! -e $T/goes-on ]] || fail "it didn't look while the lead was idle"
  passes "$cleanup"; worker working; lead_is "done"
  stays_and_says "an agent in it is working"
}

# A short one, that starts and ends between two looks at the lead: herdr counts the turns that ended.
a_turn_during_the_last_check_keeps_it() {
  lead; merged
  mkdir "$T/bin"
  cat >"$T/bin/gh" <<GH
#!/bin/sh
sed 's/"completion_seq":5/"completion_seq":6/' "$FAKE/agents" >"$T/later"; cp "$T/later" "$FAKE/agents"
exec "$root/tests/fakes/gh" "\$@"
GH
  chmod +x "$T/bin/gh"; PATH="$T/bin:$PATH"
  passes "$cleanup"
  turn_ended 5; lead_is idle
  stays_and_says "its lead had another turn meanwhile"
}
turn_ended() { jq -c --argjson seq "$1" '.completion_seq = $seq' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"; }

a_working_or_blocked_worker_keeps_it_whatever_the_user_says() {
  lead; merged
  local status
  for status in working blocked unknown; do
    rm "$FAKE/agents"; agent w1 feat-x working; worker "$status"
    exits 1 "$cleanup"
    has "Nothing was removed"; has "another agent in it"; has "it can't be dropped while that is so"; lacks "state:"
    exits 1 "$cleanup" --drop 123456789abc; has "another agent in it"
  done
  rm "$FAKE/agents"; agent w1 feat-x working; claude_screen w1 "" "⏵⏵ auto mode on · 1 shell"
  exits 1 "$cleanup"; has "a background job"
  nothing_waits; stays
}

one_that_others_build_on_stays() {
  lead; merged; pull open feat/y 8 "" feat/x
  exits 1 "$cleanup"
  has "pull request #8 is based on it"; lacks "state:"
  nothing_waits; stays
}

an_unfinished_one_says_what_would_be_lost() {
  lead; git -C "$path" commit -q --allow-empty -m "half of it"; git -C "$path" push -q origin feat/x
  pull open feat/x 7; touch "$path/draft.md"; git config branch.feat/x.coordHold true
  exits 1 "$cleanup"
  has "Nothing was removed"; has "not finished (uncommitted files)"
  has "?? draft.md"; has "half of it"; has "pull request #7: GitHub closes it"; has "on hold"; has "state: "
  nothing_waits; stays
}

it_is_dropped_only_as_the_user_saw_it() {
  lead; commit "$path"; echo a >"$path/a"; git -C "$path" add a
  exits 1 "$cleanup"
  local seen; seen=$(state)
  echo b >"$path/a"
  exits 1 "$cleanup" --drop "$seen"; has "isn't as the user saw it"; has "state: "
  nothing_waits
  passes "$cleanup" --drop "$(state)"
  # Another change before it goes: it stays.
  echo c >"$path/a"; lead_is idle
  stays_and_says "it has changed since the user saw"
  lead_is working; exits 1 "$cleanup"; passes "$cleanup" --drop "$(state)"; lead_is idle
  soon logged "w1 feat-x: removed, local branch deleted"
  [[ ! -e $path ]] || fail "still there"
}

a_lead_cleans_up_only_its_own() {
  lead; merged
  exits 1 "$cleanup" feat-y; has "type /heel cleanup feat-y in the coordinator's chat"
  nothing_waits
  passes "$cleanup" feat/x; has "as soon as your turn is over"
  lead_is idle; soon logged "w1 feat-x: removed"
}

the_coordinator_gets_the_list_or_the_one_it_names() {
  worktree feat/x; workspace w1 "$path" feat-x; merged
  worktree feat/y; workspace w2 "$path" feat-y; commit "$path"
  worktree app-coord; workspace w3 "$path" coordinator working
  cd "$path" || exit 1
  export HERDR_WORKSPACE_ID=w3 HERDR_PANE_ID=w3
  passes "$cleanup"
  has "This is the coordinator."; has "done  w1"; has "ask   w2"; lacks w3
  passes "$cleanup" feat-x; has "feat-x: done (all in main)"
  exits 1 "$cleanup" feat/y; has "commits in no merged pull request"; has "state: "
  exits 1 "$cleanup" nonsense; has "not a topic's worktree"
  stays
}

anywhere_else_it_says_what_to_do() {
  lead; merged
  HEEL_WORKER=1 exits 1 "$cleanup"; has "a worker's tab"; has "first tab, lead"
  HERDR_ENV="" exits 1 "$cleanup"; has "isn't in herdr"; has "coordinator's chat"
  worktree app-general; workspace w4 "$path" general
  HERDR_WORKSPACE_ID=w4 exits 1 "$cleanup"; has "the general session"; has "coordinator's chat"
  jq -nc --arg path "$repo" '{workspace_id: "w5", label: "app", worktree: {is_linked_worktree: false, checkout_path: $path}}' >>"$FAKE/workspaces"
  HERDR_WORKSPACE_ID=w5 exits 1 "$cleanup"; has "isn't in a topic's worktree"
  jq -nc '{workspace_id: "w6", label: "desk-coord"}' >>"$FAKE/workspaces"
  HERDR_WORKSPACE_ID=w6 exits 1 "$cleanup"; has "no repository"
  nothing_waits; stays
}

without_github_nothing_goes() {
  lead; merged; touch "$FAKE/gh-down"
  exits 1 "$cleanup"; has "Nothing was removed"
  nothing_waits; stays
}

# What Claude answers to a word it doesn't know, what start.sh says, and what the / menu shows.
every_list_of_words_has_it() {
  local skill="$root/skills/heel/SKILL.md" word
  for word in report usage settings kickoff cleanup yourself; do
    [[ $(sed -n '/^- \*\*Anything else/,/^$/p' "$skill") == *"/heel $word"* ]] || fail "an unknown word doesn't list /heel $word"
    [[ $(grep '^argument-hint:' "$skill") == *"$word"* ]] || fail "the hint lacks $word"
    exits 1 "$root/skills/heel/start.sh" nonsense; has "/heel $word"
  done
  mkdir -p "$HOME/.config/heel"; echo role >"$HOME/.config/heel/coordinator.md"
  for word in kickoff cleanup yourself; do exits 1 "$root/bin/heel" "$word"; has "type /heel $word"; done
  not_called " create "
}

for name in a_finished_topic_goes_once_its_leads_turn_is_over it_stays_if_the_lead_goes_on_or_something_opens_meanwhile a_turn_during_the_last_check_keeps_it \
  a_working_or_blocked_worker_keeps_it_whatever_the_user_says one_that_others_build_on_stays an_unfinished_one_says_what_would_be_lost \
  it_is_dropped_only_as_the_user_saw_it a_lead_cleans_up_only_its_own the_coordinator_gets_the_list_or_the_one_it_names \
  anywhere_else_it_says_what_to_do without_github_nothing_goes every_list_of_words_has_it; do check "$name"; done
finish
