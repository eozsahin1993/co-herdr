#!/usr/bin/env bash
# agents/: that the scripts take all they know about an agent from its file there. A
# copy of the repo gets a second one, "other", a stand-in: no real agent works this way.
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
  rm "$HOME/.claude/skills/heel-settings"; ln -s "$copy/skills/heel-settings" "$HOME/.claude/skills/heel-settings"
  setting Agent other
}
setting() { "$HOME/.claude/skills/heel-settings/settings.sh" --project app set "$1" "$2" >/dev/null; }
# of_kind <kind>: what herdr says all agents so far are.
of_kind() { jq -c --arg kind "$1" '.agent = $kind' "$FAKE/agents" >"$FAKE/agents.new"; mv "$FAKE/agents.new" "$FAKE/agents"; }

# choices <Key>: what the table offers for it.
choices() { awk -F'\t' -v key="$1" '$1 == "setting" {on = $2 == key} on && $1 == "choice" && $2 != "" {print $2}' <<<"$out" | tr '\n' ' '; }

the_table_offers_what_each_agent_has() {
  local settings="$T/copy/skills/heel-settings/settings.sh"
  with_other
  passes "$settings" table
  equals "$(choices 'Coordinator tool')|$(choices 'Lead tool')" "Claude Code |other "
  has $'choice\topus\topus\tThe model of the coordinator'; equals "$(choices 'Lead model')|$(choices 'Lead effort')" "default auto |default "
  has "Type a model that isn't in the list, by the name other knows it by."
  passes "$settings" now Lead; equals "$out" ""
  passes "$settings" pick 'Lead model' big
  passes "$settings" table; [[ $(grep $'^setting\tLead model\t' <<<"$out") == *$'\tmodel\tbig\t\tdefault\t'* ]] || fail "$out"
  # With names of its own, it offers those.
  # shellcheck disable=SC2016  # its own text
  printf 'agent_models="big small"\nagent_efforts="hot"\nagent_runs_as() { printf "%%s\\thot\\n" "${1:-small}"; }\n' >>"$copy/agents/other.sh"
  passes "$settings" table; equals "$(choices 'Worker model')|$(choices 'Worker effort')" "default auto big small |default hot "
  passes "$settings" now Worker; equals "$out" $'small\thot'
}

# The agent runs apart from settings.sh, so that a time limit can end all of it. It doesn't outlive that all the same.
what_ends_the_settings_ends_the_agent_they_ask() {
  local asked shell
  with_other
  # shellcheck disable=SC2016  # its own text
  printf 'agent_check_model() { sleep 300 & echo "$!" >"%s"; wait; }\n' "$T/asked" >>"$copy/agents/other.sh"
  "$copy/skills/heel-settings/settings.sh" --project app set "Lead model" big >/dev/null 2>&1 & shell=$!
  until [[ -s $T/asked ]]; do kill -0 "$shell" || fail "it didn't ask"; sleep 0.05; done
  asked=$(cat "$T/asked"); kill -0 "$asked"
  kill "$shell"; wait "$shell"; equals "$?" 143
  for _ in {1..40}; do kill -0 "$asked" 2>/dev/null || return 0; sleep 0.05; done
  kill "$asked"; fail "it went on"
}

the_setting_picks_the_agent_of_a_lead() {
  with_other; setting "Lead model" "big hot"
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  called "herdr agent start fix-x --kind other --pane pNew -- --as=lead --checks=auto --brain=big --heat=hot"
  not_called "--permission-mode"
}

# Neither Claude's models, set for all projects, nor its efforts.
it_never_gets_what_was_set_for_claude() {
  with_other
  "$root/skills/heel-settings/settings.sh" --shared set "Lead model" "sonnet high" >/dev/null
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  has "model default"
  called "herdr agent start fix-x --kind other --pane pNew -- --as=lead --checks=auto"; not_called --brain; not_called --heat
  exits 1 "$copy/skills/heel-settings/settings.sh" --project app set "Lead model" "big cold"
  has "Other has no effort cold"
}

# What is written without a name is for Claude Code, and stays so whatever else comes.
a_model_only_counts_for_the_agent_it_was_written_for() {
  local settings="$T/copy/skills/heel-settings/settings.sh" files="$HOME/.config/heel"
  is() { passes "$settings" get "$1"; equals "$(grep -v '^settings.sh: ' <<<"$out")" "$2"; }
  with_other; passes "$settings" remove Agent
  passes "$settings" --shared set 'Lead model' 'sonnet high'
  passes "$settings" --shared set 'Worker model' sonnet
  passes "$settings" --shared set 'Coordinator model' 'opus max'
  passes "$settings" set Agent other
  is 'Lead model' ""; has "Lead model in the settings of app: sonnet is for claude, so it doesn't count here"
  is 'Lead effort' ""; is 'Worker model' ""; is 'Coordinator model' opus; is 'Coordinator effort' max
  passes "$settings" show --chat; has "| Lead model | not set: other's own default. sonnet is for claude | default |"
  passes "$settings" show; has "| Lead model | not set (sonnet is for claude) | default |"
  passes "$settings" set 'Worker model' 'big hot'
  is 'Worker model' big; is 'Worker effort' hot
  equals "$(grep '^- ' "$files/projects/app.md")" "- Agent: other
- Lead model:
- Worker model: big (other)
- Worker effort: hot (other)"
  exits 1 "$settings" set 'Lead model' 'sonnet (claude)'; has "Lead model can't be for claude"
  passes "$settings" --project web get 'Worker model'; equals "$out" sonnet
  passes "$settings" set Agent claude
  is 'Worker model' sonnet; has "big is for other"; is 'Worker effort' ""; is 'Lead effort' high
  passes "$settings" show --chat; has "| Worker model | sonnet, at its default effort. big is for other | all projects |"
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/x; lacks "is for"
  passes "$settings" set 'Lead model' 'opus (claude)'
  equals "$(grep 'Lead model' "$files/projects/app.md")" "- Lead model: opus"
  passes "$settings" remove Agent
  passes "$settings" --shared set Agent other  # all projects run on it now: still not with Claude's
  is 'Lead model' ""; is 'Lead effort' ""; is 'Worker model' big
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/y; has "opus is for claude, so it doesn't count here"; has "model default"
  passes "$settings" set Agent nobody
  exits 1 "$settings" set 'Lead model' big; has "doesn't work with the agent nobody yet"
}

and_of_a_worker() {
  with_other; setting Permissions manual
  worktree feat/x; workspace w1 "$path" feat-x working; agent w1 feat-x working
  cd "$path" || exit 1
  HERDR_WORKSPACE_ID=w1 passes "$copy/skills/heel-kickoff/start-worker.sh" tests
  called "herdr agent start feat-x-tests --kind other --pane pNew -- --as=worker --checks=manual"
}

without_the_setting_its_claude() {
  with_other; "$root/skills/heel-settings/settings.sh" --project app remove Agent >/dev/null
  passes "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  called "herdr agent start fix-x --kind claude --pane pNew -- --permission-mode auto"
}

an_agent_without_a_file_starts_nothing() {
  local bad
  for bad in codex load ../claude; do
    setting Agent "$bad"
    exits 1 "$root/skills/heel-kickoff/start-lead.sh" fix/x
    has "doesn't work with the agent $bad yet, only with: claude"
    not_called "worktree create"; not_called "agent start"
  done
}

its_own_screen_says_whether_a_job_runs() {
  with_other
  agent w1 feat-x idle; of_kind other
  screen w1 "jobs: 0"
  passes "$copy/skills/heel-watch/wait-agent.sh" feat-x; has "feat-x settled"
  screen w1 "jobs: 2"
  exits 1 "$copy/skills/heel-watch/wait-agent.sh" feat-x; has "feat-x gone"
}

leads_of_both_kinds_are_each_read_their_own_way() {
  with_other
  worktree feat/x; workspace w1 "$path" feat-x; agent w1 feat-x idle; of_kind other
  screen w1 "jobs: 1"
  worktree feat/y; workspace w2 "$path" feat-y; agent w2 feat-y idle
  claude_screen w2 "talk" "auto mode on · 1 shell · ↓ to manage"
  worktree feat/z; workspace w3 "$path" feat-z; agent w3 feat-z idle
  claude_screen w3 "jobs: 1" "auto mode on"
  passes "$copy/skills/heel-watch/quiet.sh"
  equals "$(awk '{print $1, $2}' <<<"$out")" $'wait feat-x\nwait feat-y\nread feat-z'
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
  agent w1 feat-x blocked; of_kind codex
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

check what_ends_the_settings_ends_the_agent_they_ask
check the_setting_picks_the_agent_of_a_lead
check the_table_offers_what_each_agent_has
check it_never_gets_what_was_set_for_claude
check a_model_only_counts_for_the_agent_it_was_written_for
check and_of_a_worker
check without_the_setting_its_claude
check an_agent_without_a_file_starts_nothing
check its_own_screen_says_whether_a_job_runs
check leads_of_both_kinds_are_each_read_their_own_way
check its_question_is_closed_with_its_own_key
check one_that_herdr_knows_and_we_dont_is_read_as_claude
check a_missing_file_never_reads_as_no_job
finish
