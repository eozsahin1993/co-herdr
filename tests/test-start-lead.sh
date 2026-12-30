#!/usr/bin/env bash
# skills/heel-kickoff/start-lead.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/heel-kickoff/start-lead.sh"
limit() { "$root/skills/heel-settings/settings.sh" set Workers "$1" >/dev/null; }
lead_model() { "$root/skills/heel-settings/settings.sh" set "Lead model" "$1" >/dev/null; }
# busy_lead <n> <status>
busy_lead() { workspace "w$1" "$T/worktrees/$1" "feat-$1"; agent "w$1" "feat-$1" "$2"; }
nothing_started() { not_called "worktree create"; not_called "agent start"; }

starts_a_lead_on_a_new_branch() {
  passes "$start" fix/login-timeout
  has "lead fix-login-timeout: branch fix/login-timeout from origin/main"
  has "permissions auto"
  called "agent start fix-login-timeout "
  equals "$(git -C "$HOME/.herdr/worktrees/app/fix-login-timeout" branch --show-current)" fix/login-timeout
}

the_workspace_is_named_with_the_type() {
  passes "$start" fix/login-timeout; called "--label fix-login-timeout "
  passes "$start" docs/coordinator; called "--label docs-coordinator "   # not taken for the coordinator's
  passes "$start" docs/general; called "--label docs-general "
}

the_first_tab_is_the_leads() { passes "$start" fix/x; called "herdr tab rename tNew lead"; }

# settings_of <agent>: what it got in --settings, which comes last. Without the hooks: see test-guard.sh.
settings_of() { session_settings "$1" | jq -c 'del(.hooks, .env.TURN_FILE, .env.TURN_START)'; }
leads_keep_their_notifications() { passes "$start" fix/x; equals "$(settings_of fix-x)" '{"env":{"HEEL_REVIEW_HOOK":"1"}}'; }

no_topic_is_called_try() { exits 1 "$start" try/new-colors; has "no topic can be called try/"; not_called "worktree create"; }

# One that ended, on another model: also after the next restart of herdr.
a_lead_can_be_continued_on_another_model() {
  "$root/skills/heel-settings/settings.sh" set Permissions acceptEdits >/dev/null; passes "$start" fix/x --model sonnet
  local turns="$repo/.git/worktrees/fix-x/turns"
  exits 1 "$start" fix/x --again w1; has "nothing says which conversation was fix-x's"
  "$root/skills/heel-watch/hook.sh" <<<'{"hook_event_name": "SessionStart", "source": "startup", "session_id": "abc-1"}'; [[ ! -e $turns/fix-x.json ]] || fail "without TURN_FILE it wrote to $turns"
  TURN_FILE="$turns/fix-x.json" "$root/skills/heel-watch/hook.sh" <<<'{"hook_event_name": "SessionStart", "source": "startup", "session_id": "abc-1"}'
  "$root/skills/heel-settings/settings.sh" set Permissions manual >/dev/null; : >"$FAKE/calls"
  jq -nc --arg cwd "$HOME/.herdr/worktrees/app/fix-x" --arg other "$repo" '{pane_id: "w1", cwd: $cwd}, {pane_id: "w2", cwd: $other} | . + {workspace_id: "wNew", tab_id: "t", runs: "", rect: {x: 0, y: 0, width: 300, height: 80}}' >"$FAKE/panes"
  exits 1 "$start" fix/x --again w2; has "pane w2 is in $repo, not in"; exits 1 "$start" fix/x --again w3; has "Nothing was started"; not_called "agent start"
  # Nothing is typed behind what the user has typed, or while something runs there.
  cp "$FAKE/panes" "$T/panes"; jq -c 'if .pane_id == "w1" then .typed = "make deploy" else . end' "$T/panes" >"$FAKE/panes"
  exits 1 "$start" fix/x --again w1; has "something may be typed in pane w1"; not_called "agent start"
  jq -c 'if .pane_id == "w1" then .runs = "vim" else . end' "$T/panes" >"$FAKE/panes"; exits 1 "$start" fix/x --again w1; has "something still runs in pane w1"; not_called "agent start"
  cp "$T/panes" "$FAKE/panes"
  bash -c 'source "$0"; turn_unknown "$1"' "$root/skills/heel-watch/turn.sh" "$turns/fix-x.json"  # its last turn couldn't be written down
  passes "$start" fix/x --again w1 --model opus --effort high; has "lead fix-x: continued in pane w1"; has "permissions manual, model opus, effort high"
  called "herdr agent start fix-x --kind claude --pane w1 -- --resume abc-1 --permission-mode manual --model opus --effort high --settings $turns/fix-x.settings.json"
  equals "$(jq -r .env.TURN_START "$turns/fix-x.settings.json")" "$(jq -nc --arg file "$turns/fix-x.settings.json" '["claude","--resume","<conversation>","--permission-mode","manual","--model","opus","--effort","high","--settings",$file]')"
  not_called "worktree create"
  agent w1 fix-x idle; exits 1 "$start" fix/x --again w1; has "already named fix-x"
  exits 1 "$start" fix/y --again w1; has "there is no worktree"; exits 2 "$start" fix/x --again w1 --base main
}

a_worker_starts_no_lead() {
  HEEL_WORKER=1 exits 1 "$start" fix/x
  has "only a lead starts workers"
  nothing_started
}

without_a_limit_any_number_may_be_busy() {
  busy_lead 1 working; busy_lead 2 working; busy_lead 3 blocked
  passes "$start" fix/x
  limit none
  passes "$start" fix/y
}

at_the_limit_nothing_starts() {
  limit 2
  busy_lead 1 working; busy_lead 2 blocked
  exits 1 "$start" fix/x
  has "2 leads and workers are already busy"
  has "Busy at once: 2"
  nothing_started
}

under_the_limit_it_starts() {
  limit 2
  busy_lead 1 working; busy_lead 2 idle; busy_lead 3 "done"
  passes "$start" fix/x
  called "agent start fix-x "
}

only_this_repos_other_leads_count() {
  limit 1
  worktree own/tree
  workspace w1 "$path" own-tree; agent w1 own-tree working
  workspace w2 "$T/elsewhere" theirs working "$T/code/other/.git"; agent w2 theirs working
  cd "$path" || exit 1
  passes "$start" fix/x
}

coordinators_and_the_general_session_do_not_count() {
  limit 1
  not_topics working
  passes "$start" fix/x
}

a_lead_named_like_general_counts() {
  limit 1
  workspace w1 "$T/worktrees/docs-foo-general" docs-foo-general; agent w1 docs-foo-general working
  exits 1 "$start" fix/x
  has "1 leads and workers are already busy"
  nothing_started
}

a_name_like_a_coordinators_is_refused() {
  local slug
  for slug in fix/coord fix/my-coord; do
    exits 1 "$start" "$slug"
    has "is a coordinator's"
  done
  nothing_started
  passes "$start" fix/coord-role
}

setup_runs_in_the_worktree_before_the_lead() {
  passes "$start" fix/x --setup 'pwd >where'
  equals "$(cat "$HOME/.herdr/worktrees/app/fix-x/where")" "$HOME/.herdr/worktrees/app/fix-x"
}

a_setup_that_works_prints_nothing() {
  passes "$start" fix/x --setup 'echo installing; echo a warning >&2'
  lacks installing
  lacks warning
  [[ -z $(ls "$HOME/.config/heel/state") ]] || fail "it left its output behind"
}

a_failed_setup_starts_no_lead() {
  exits 1 "$start" fix/x --setup 'false'
  has "the setup failed"; lacks "brief"
  exits 1 "$start" fix/y --setup 'seq 1000 1999; false'
  lacks 1900
  has 1999
  equals "$(wc -l <"$HOME/.config/heel/state/app.fix-y.setup.log" | tr -d ' ')" 1000
  not_called "agent start"
}

base_picks_the_branch_to_start_from() {
  git checkout -q -b feat/lower
  commit "$repo"
  git push -q origin feat/lower
  passes "$start" fix/x --base feat/lower
  equals "$(git rev-parse fix/x)" "$(git rev-parse feat/lower)"
}

leads_get_the_projects_permission_mode() {
  "$root/skills/heel-settings/settings.sh" set Permissions manual >/dev/null
  passes "$start" fix/x
  has "permissions manual"
  called "--permission-mode manual"
}

the_settings_for_all_projects_count_for_leads() {
  local settings="$root/skills/heel-settings/settings.sh"
  "$settings" --shared set Permissions manual >/dev/null
  "$settings" --shared set "Lead model" opus >/dev/null
  "$settings" --shared set Workers 1 >/dev/null
  passes "$start" fix/x
  has "permissions manual"; has "model opus"
  workspace w1 "$T/w1" feat-a working; agent w1 feat-a working
  exits 1 "$start" fix/y
  has "allows 1 at once"
  limit 2; lead_model sonnet
  passes "$start" fix/y
  has "model sonnet"
}

without_a_lead_model_claude_gets_its_default() {
  passes "$start" fix/x
  has "model default"
  called "agent start fix-x "
  not_called "--model"
}

a_fixed_lead_model_goes_to_every_lead() {
  lead_model sonnet
  passes "$start" fix/x
  has "model sonnet"
  called "--permission-mode auto --model sonnet"
}

auto_without_a_model_starts_on_the_default_and_says_so() {
  lead_model auto
  passes "$start" fix/x
  has "model default (Lead model is auto, and no --model was given)"
  called "agent start fix-x "
  not_called "--model"
}

auto_with_a_model_uses_it() {
  lead_model auto
  passes "$start" fix/x --model opus
  has "model opus"
  called "--model opus"
}

a_model_for_one_task_beats_the_setting() {
  lead_model sonnet
  passes "$start" fix/x --model opus
  has "model opus"
  called "--model opus"
  not_called "--permission-mode auto --model sonnet"
}

a_lead_model_of_several_words_is_refused() {
  by_hand "Lead model" "sonnet for now"
  exits 1 "$start" fix/x
  has "one word each"
  nothing_started
  lead_model sonnet
  exits 1 "$start" fix/x --model "opus xhigh"; has "one word each"
  exits 1 "$start" fix/x --model -p; has "one word each"
  exits 2 "$start" fix/x --effort=high
  local wrong
  for wrong in "opus (cheap)" "--continue"; do
    "$root/skills/heel-settings/settings.sh" --shared set "Lead model" sonnet >/dev/null
    by_hand "Lead model" "$wrong"
    exits 1 "$start" fix/x; has "one word each"; has "not: $wrong"
  done
  chmod 000 "$HOME/.config/heel/projects/app.md"
  exits 1 "$start" fix/x; has "can't read"
  nothing_started
}

the_effort_goes_along() {
  lead_model "opus xhigh"
  passes "$start" fix/x
  has "model opus, effort xhigh"
  called "--permission-mode auto --model opus --effort xhigh"
  lead_model default; "$root/skills/heel-settings/settings.sh" set "Lead effort" max >/dev/null
  passes "$start" fix/y
  has "model default, effort max"
  called "agent start fix-y --kind claude --pane pNew -- --permission-mode auto --effort max"
}

a_model_or_effort_for_one_topic_wins() {
  lead_model "sonnet high"
  passes "$start" fix/a --effort low; called "--model sonnet --effort low"
  passes "$start" fix/b --model opus; called "--model opus --effort high"
  passes "$start" fix/c --model opus --effort max; called "--model opus --effort max"
  passes "$start" fix/d --model default --effort default; has "model default"; lacks effort
  called "agent start fix-d --kind claude --pane pNew -- --permission-mode auto"
  lead_model "auto high"
  passes "$start" fix/e --model haiku; called "--model haiku --effort high"
}

the_worker_model_is_not_for_leads() {
  "$root/skills/heel-settings/settings.sh" set "Worker model" "sonnet low" >/dev/null
  passes "$start" fix/x
  has "model default"; not_called "agent start fix-x --kind claude --pane pNew -- --permission-mode auto --model"
}

one_from_before_there_was_a_lead_model_is() {
  by_hand "Worker model" sonnet
  passes "$start" fix/x
  called "--model sonnet"
}

an_effort_claude_doesnt_have_starts_nothing() {
  exits 1 "$start" fix/x --effort hihg
  has "Claude Code has no effort hihg, only low, medium, high, xhigh, max. Nothing was started"
  by_hand "Lead model" "opus hihg"
  exits 1 "$start" fix/x; has "no effort hihg"
  nothing_started
}

a_model_without_efforts_starts_and_says_so() {
  lead_model "claude-haiku-4-5 high"
  passes "$start" fix/x
  has "claude-haiku-4-5 has no effort levels"
  called "agent start fix-x "
}

leads_get_the_status_line_when_it_is_installed() {
  passes "$start" fix/x
  not_called statusLine
  mkdir -p "$HOME/.config/heel"
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  passes "$start" fix/y
  equals "$(settings_of fix-y | jq -c .statusLine)" '{"type":"command","command":"~/.config/heel/dashboard/status-line.sh"}'
}

leads_and_workers_get_the_message_color() {
  "$root/skills/heel-settings/settings.sh" --shared set "Message color" theme >/dev/null
  passes "$start" fix/x
  equals "$(settings_of fix-x | jq -c '[.theme, .maxProseWidth]')" '["custom:heel-theme",90]'
  cd "$HOME/.herdr/worktrees/app/fix-x" || exit 1
  workspace w1 "$PWD" fix-x; agent w1 fix-x working
  HERDR_WORKSPACE_ID=w1 passes "$root/skills/heel-kickoff/start-worker.sh" tests
  local settings; settings=$(session_settings fix-x-tests)
  equals "$(jq -c '[.theme, .maxProseWidth, .permissions.deny]' <<<"$settings")" '["custom:heel-theme",90,["AskUserQuestion"]]'
}

settings_that_cant_be_read_stop_it() {
  rm "$HOME/.claude/skills/heel-settings"; mkdir "$HOME/.claude/skills/heel-settings"
  printf '#!/bin/sh\nexit 1\n' >"$HOME/.claude/skills/heel-settings/settings.sh"
  chmod +x "$HOME/.claude/skills/heel-settings/settings.sh"
  exits 1 "$start" fix/x
  has "can't read Agent in the settings of app"
  nothing_started
}

wrong_calls_are_refused() {
  exits 2 "$start"
  exits 2 "$start" fix/x --nonsense
  exits 1 "$start" no-type
  has "<type>/<slug>"
  exits 1 "$start" fix/a-slug-that-is-much-too-long-for-herdr
  has "too long for a herdr name"
  agent w9 fix-x idle
  exits 1 "$start" fix/x
  has "already named fix-x"
  HERDR_ENV="" exits 1 "$start" fix/y
  has "from inside a herdr pane"
  nothing_started
}

check starts_a_lead_on_a_new_branch
check the_workspace_is_named_with_the_type
check the_first_tab_is_the_leads
check leads_keep_their_notifications
check no_topic_is_called_try
check a_lead_can_be_continued_on_another_model
check a_worker_starts_no_lead
check without_a_limit_any_number_may_be_busy
check at_the_limit_nothing_starts
check under_the_limit_it_starts
check only_this_repos_other_leads_count
check coordinators_and_the_general_session_do_not_count
check a_lead_named_like_general_counts
check a_name_like_a_coordinators_is_refused
check setup_runs_in_the_worktree_before_the_lead
check a_setup_that_works_prints_nothing
check a_failed_setup_starts_no_lead
check base_picks_the_branch_to_start_from
check leads_get_the_projects_permission_mode
check the_settings_for_all_projects_count_for_leads
check without_a_lead_model_claude_gets_its_default
check a_fixed_lead_model_goes_to_every_lead
check auto_without_a_model_starts_on_the_default_and_says_so
check auto_with_a_model_uses_it
check a_model_for_one_task_beats_the_setting
check a_lead_model_of_several_words_is_refused
check the_effort_goes_along
check a_model_or_effort_for_one_topic_wins
check the_worker_model_is_not_for_leads
check one_from_before_there_was_a_lead_model_is
check an_effort_claude_doesnt_have_starts_nothing
check a_model_without_efforts_starts_and_says_so
check leads_get_the_status_line_when_it_is_installed
check leads_and_workers_get_the_message_color
check settings_that_cant_be_read_stop_it
check wrong_calls_are_refused
finish
