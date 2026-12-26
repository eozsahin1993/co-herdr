#!/usr/bin/env bash
# skills/kickoff/start-worker.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/kickoff/start-worker.sh"
limit() { "$root/skills/coord-settings/settings.sh" set Workers "$1" >/dev/null; }
worker_model() { "$root/skills/coord-settings/settings.sh" set "Worker model" "$1" >/dev/null; }
# busy_worker <n> <status>
busy_worker() { workspace "w$1" "$T/worktrees/$1" "feat-$1"; agent "w$1" "feat-$1" "$2"; }
nothing_started() { not_called "worktree create"; not_called "agent start"; }

starts_a_worker_on_a_new_branch() {
  passes "$start" fix/login-timeout
  has "worker fix-login-timeout: branch fix/login-timeout from origin/main"
  has "permissions auto"
  called "agent start fix-login-timeout "
  equals "$(git -C "$HOME/.herdr/worktrees/app/fix-login-timeout" branch --show-current)" fix/login-timeout
}

the_first_tab_is_the_leads() { passes "$start" fix/x; called "herdr tab rename tNew lead"; }

leads_keep_their_notifications() { passes "$start" fix/x; not_called "--settings"; }

a_helper_starts_no_worker() {
  HERDR_COORD_HELPER=1 exits 1 "$start" fix/x
  has "only a lead starts helpers"
  nothing_started
}

without_a_limit_any_number_may_be_busy() {
  busy_worker 1 working; busy_worker 2 working; busy_worker 3 blocked
  passes "$start" fix/x
  limit none
  passes "$start" fix/y
}

at_the_limit_nothing_starts() {
  limit 2
  busy_worker 1 working; busy_worker 2 blocked
  exits 1 "$start" fix/x
  has "2 workers are already busy"
  has "Workers: 2"
  nothing_started
}

under_the_limit_it_starts() {
  limit 2
  busy_worker 1 working; busy_worker 2 idle; busy_worker 3 "done"
  passes "$start" fix/x
  called "agent start fix-x "
}

only_this_repos_other_workers_count() {
  limit 1
  worktree own/tree
  workspace w1 "$path" own-tree; agent w1 own-tree working
  workspace w2 "$T/elsewhere" theirs working "$T/code/other/.git"; agent w2 theirs working
  cd "$path" || exit 1
  passes "$start" fix/x
}

coordinators_and_the_general_session_do_not_count() {
  limit 1
  not_workers working
  passes "$start" fix/x
}

a_worker_named_like_general_counts() {
  limit 1
  workspace w1 "$T/worktrees/docs-foo-general" docs-foo-general; agent w1 docs-foo-general working
  exits 1 "$start" fix/x
  has "1 workers are already busy"
  nothing_started
}

a_name_like_a_coordinators_is_refused() {
  local slug
  for slug in fix/coord fix/herdr-coord; do
    exits 1 "$start" "$slug"
    has "is a coordinator's"
  done
  nothing_started
  passes "$start" fix/coord-role
}

setup_runs_in_the_worktree_before_the_worker() {
  passes "$start" fix/x --setup 'pwd >where'
  equals "$(cat "$HOME/.herdr/worktrees/app/fix-x/where")" "$HOME/.herdr/worktrees/app/fix-x"
}

a_setup_that_works_prints_nothing() {
  passes "$start" fix/x --setup 'echo installing; echo a warning >&2'
  lacks installing
  lacks warning
  [[ -z $(ls "$HOME/.claude/herdr-coord/state") ]] || fail "it left its output behind"
}

a_failed_setup_starts_no_worker() {
  exits 1 "$start" fix/x --setup 'false'
  has "the setup failed"
  exits 1 "$start" fix/y --setup 'seq 1000 1999; false'
  lacks 1900
  has 1999
  equals "$(wc -l <"$HOME/.claude/herdr-coord/state/app.fix-y.setup.log" | tr -d ' ')" 1000
  not_called "agent start"
}

base_picks_the_branch_to_start_from() {
  git checkout -q -b feat/lower
  commit "$repo"
  git push -q origin feat/lower
  passes "$start" fix/x --base feat/lower
  equals "$(git rev-parse fix/x)" "$(git rev-parse feat/lower)"
}

workers_get_the_projects_permission_mode() {
  "$root/skills/coord-settings/settings.sh" set Permissions manual >/dev/null
  passes "$start" fix/x
  has "permissions manual"
  called "--permission-mode manual"
}

without_a_worker_model_claude_gets_its_default() {
  passes "$start" fix/x
  has "model default"
  called "agent start fix-x "
  not_called "--model"
}

a_fixed_worker_model_goes_to_every_worker() {
  worker_model sonnet
  passes "$start" fix/x
  has "model sonnet"
  called "--permission-mode auto --model sonnet"
}

auto_without_a_model_starts_on_the_default_and_says_so() {
  worker_model auto
  passes "$start" fix/x
  has "model default (Worker model is auto, and no --model was given)"
  called "agent start fix-x "
  not_called "--model"
}

auto_with_a_model_uses_it() {
  worker_model auto
  passes "$start" fix/x --model opus
  has "model opus"
  called "--model opus"
}

a_model_for_one_task_beats_the_setting() {
  worker_model sonnet
  passes "$start" fix/x --model opus
  has "model opus"
  called "--model opus"
  not_called "--model sonnet"
}

a_worker_model_of_several_words_is_refused() {
  worker_model "sonnet for now"
  exits 1 "$start" fix/x
  has "must be one word"
  nothing_started
}

workers_get_the_status_line_when_it_is_installed() {
  passes "$start" fix/x
  not_called "--settings"
  mkdir -p "$HOME/.claude/herdr-coord"
  ln -s "$root/dashboard" "$HOME/.claude/herdr-coord/dashboard"
  passes "$start" fix/y
  called '--permission-mode auto --settings {"statusLine":{"type":"command","command":"~/.claude/herdr-coord/dashboard/status-line.sh"}}'
}

settings_that_cant_be_read_stop_it() {
  rm "$HOME/.claude/skills/coord-settings"; mkdir "$HOME/.claude/skills/coord-settings"
  printf '#!/bin/sh\nexit 1\n' >"$HOME/.claude/skills/coord-settings/settings.sh"
  chmod +x "$HOME/.claude/skills/coord-settings/settings.sh"
  exits 1 "$start" fix/x
  has "can't read Workers in the settings of app"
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

check starts_a_worker_on_a_new_branch
check the_first_tab_is_the_leads
check leads_keep_their_notifications
check a_helper_starts_no_worker
check without_a_limit_any_number_may_be_busy
check at_the_limit_nothing_starts
check under_the_limit_it_starts
check only_this_repos_other_workers_count
check coordinators_and_the_general_session_do_not_count
check a_worker_named_like_general_counts
check a_name_like_a_coordinators_is_refused
check setup_runs_in_the_worktree_before_the_worker
check a_setup_that_works_prints_nothing
check a_failed_setup_starts_no_worker
check base_picks_the_branch_to_start_from
check workers_get_the_projects_permission_mode
check without_a_worker_model_claude_gets_its_default
check a_fixed_worker_model_goes_to_every_worker
check auto_without_a_model_starts_on_the_default_and_says_so
check auto_with_a_model_uses_it
check a_model_for_one_task_beats_the_setting
check a_worker_model_of_several_words_is_refused
check workers_get_the_status_line_when_it_is_installed
check settings_that_cant_be_read_stop_it
check wrong_calls_are_refused
finish
