#!/usr/bin/env bash
# agents/: that the scripts take all they know about an agent from its file there. A copy of the repo gets a second one,
# "other", a stand-in: no real agent works this way. The program knows only the kinds that it was built with, so its settings are
# made up here as well. That it goes by agents/ too is checked in Rust, with made-up kinds: dashboard/src/tests/agents.rs says where.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# with_other: the copy, in $copy, with the project's leads and workers on "other".
with_other() {
  copy="$T/copy"; mkdir "$copy"
  cp -R "$root/agents" "$root/bin" "$root/skills" "$root/dashboard" "$copy/"
  cat >"$copy/agents/other.sh" <<'OTHER'
agent_name=Other
agent_topic_args() { agent_args=("--as=$1" "--checks=$2" ${3:+"--brain=$3"} ${4:+"--heat=$4"}); }
agent_check_model() { [[ $2 != cold ]] || { echo "Other has no effort cold"; return 1; }; }
agent_clean_env() { :; }
agent_shows_background_job() { grep '^jobs: [1-9]' >/dev/null; }
agent_question() { local screen; screen=$(cat); [[ $screen == *"PICK ONE"* ]] || return 1; echo "$screen"; }
agent_close_question=ctrl+x
OTHER
  by_hand Agent other; knows_other
}
# knows_other [<Lead model> <Lead effort>]: settings of a program that was built with it.
knows_other() {
  local of="$HOME/.claude/skills/heel-settings" its=""
  [[ -z ${1:-} ]] || its="*' get Lead model') echo $1 ;; *' get Lead effort') echo $2 ;;"
  rm -rf "$of"; mkdir "$of"
  cat >"$of/settings.sh" <<SETTINGS
#!/bin/sh
case "\$*" in
  *' check Agent other') ;;
  $its
  *) exec "$copy/skills/heel-settings/settings.sh" "\$@" ;;
esac
SETTINGS
  chmod +x "$of/settings.sh"
}
setting() { "$HOME/.claude/skills/heel-settings/settings.sh" --project app set "$1" "$2" >/dev/null; }
# of_kind <kind>: what herdr says all agents so far are.
of_kind() { jq -c --arg kind "$1" '.agent = $kind' "$FAKE/agents" >"$FAKE/agents.new"; mv "$FAKE/agents.new" "$FAKE/agents"; }

the_setting_picks_the_agent_of_a_lead() {
  with_other; knows_other big hot
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  called "herdr agent start fix-x --kind other --pane pNew -- --as=lead --checks=auto --brain=big --heat=hot"
  not_called "--permission-mode"
}

# Neither Claude's models, set for all projects, nor its efforts.
it_never_gets_what_was_set_for_claude() {
  with_other
  "$root/skills/heel-settings/settings.sh" --shared set "Lead model" "sonnet high" >/dev/null
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  has "sonnet is for claude, so it doesn't count here"; has "model default"
  called "herdr agent start fix-x --kind other --pane pNew -- --as=lead --checks=auto"; not_called --brain; not_called --heat
}

without_the_setting_its_claude() {
  with_other; "$root/skills/heel-settings/settings.sh" --project app remove Agent >/dev/null
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  called "herdr agent start fix-x --kind claude --pane pNew -- --permission-mode auto"
}

an_agent_without_a_file_starts_nothing() {
  local bad
  for bad in nobody load ../claude; do
    by_hand Agent "$bad"
    exits 1 "$root/skills/heel-kickoff/start-lead.sh" fix/x
    has "doesn't work with the agent $bad yet, only with: "
    not_called "worktree create"; not_called "agent start"
  done
}

# Its file alone was enough once. What the program starts a worker of another kind with is tested in dashboard/src/start/tests/.
nor_does_one_that_the_program_doesnt_know() {
  with_other; rm -r "$HOME/.claude/skills/heel-settings"; ln -s "$copy/skills/heel-settings" "$HOME/.claude/skills/heel-settings"
  exits 1 "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  has "doesn't work with the agent other yet, only with: "; has "Nothing was started: change Agent in the settings of app"
  lacks "nothing was set"; not_called "worktree create"; not_called "agent start"
  worktree feat/x; workspace w1 "$path" feat-x working; agent w1 feat-x working
  cd "$path" || exit 1
  HERDR_WORKSPACE_ID=w1 exits 1 "$copy/skills/heel-kickoff/start-worker.sh" tests
  has "doesn't work with the agent other yet, only with: "; has "Nothing was started: change Agent in the settings of app"
  not_called "tab create"; not_called "agent start"
}

its_own_screen_says_whether_a_job_runs() {
  with_other
  agent w1 feat-x idle; of_kind other
  screen w1 "jobs: 0"
  passes "$copy/skills/heel-watch/wait-agent.sh" feat-x; has "feat-x settled"
  screen w1 "jobs: 2"
  exits 1 "$copy/skills/heel-watch/wait-agent.sh" feat-x; has "feat-x gone"
}

its_question_is_closed_with_its_own_key() {
  with_other
  agent w1 feat-x blocked; of_kind other
  screen w1 "PICK ONE: blue, red"
  passes "$copy/skills/heel-watch/answer.sh" feat-x blue
  called "herdr agent send-keys feat-x ctrl+x"
  called "Their answer: blue"
}

one_that_herdr_knows_and_we_dont_is_read_as_claude() {
  agent w1 feat-x blocked; of_kind nobody
  screen w1 "Allow this command? y/n"
  exits 1 "$root/skills/heel-watch/answer.sh" feat-x yes
  has "waits on an approval"; not_called "send-keys"
}

a_missing_file_never_reads_as_no_job() {
  with_other; rm "$copy/agents/claude.sh"
  worktree feat/x; workspace w1 "$path" feat-x
  git -C "$path" commit -q --allow-empty -m work
  git -C "$repo" merge -q --ff-only feat/x; git -C "$repo" push -q
  screen w1 "nothing"
  passes "$copy/skills/heel-cleanup/sweep.sh"
  has "background job running"
}

check the_setting_picks_the_agent_of_a_lead
check it_never_gets_what_was_set_for_claude
check without_the_setting_its_claude
check an_agent_without_a_file_starts_nothing
check nor_does_one_that_the_program_doesnt_know
check its_own_screen_says_whether_a_job_runs
check its_question_is_closed_with_its_own_key
check one_that_herdr_knows_and_we_dont_is_read_as_claude
check a_missing_file_never_reads_as_no_job
finish
