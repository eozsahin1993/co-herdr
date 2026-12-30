#!/usr/bin/env bash
# skills/heel-kickoff/start-worker.sh with the real git and its real words and exit status. What it does with which settings is tested
# in dashboard/src/start/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/heel-kickoff/start-worker.sh"
nothing_started() { not_called "tab create"; not_called "agent start"; }

# lead [<branch>] [<label>]: be the working lead of a topic, in its worktree.
lead() {
  worktree "${1:-feat/x}"
  local name; name=$(basename "$path")
  workspace w1 "$path" "${2:-$name}" working; agent w1 "$name" working
  cd "$path" || exit 1
  export HERDR_WORKSPACE_ID=w1 HERDR_PANE_ID=w1
}

starts_a_worker_in_a_named_tab() {
  lead
  passes "$start" tests
  has "worker feat-x-tests: tab tNew (tests), pane pNew, permissions auto, model default"
  has "herdr tab close tNew"
  called "herdr tab create --workspace w1 --cwd $path --label tests --env HEEL_WORKER=1 --no-focus"
  called "herdr agent start feat-x-tests --kind claude --pane pNew -- --permission-mode auto "
}

a_worker_notifies_nobody_and_asks_only_its_lead() {
  lead
  passes "$start" tests
  # The fake writes the arguments as one line, with the settings last.
  local settings; settings=$(session_settings feat-x-tests)
  equals "$(jq -c '[.preferredNotifChannel, .agentPushNotifEnabled, .inputNeededNotifEnabled, .permissions.deny]' <<<"$settings")" \
    '["notifications_disabled",false,false,["AskUserQuestion"]]'
  [[ ! -e $HOME/.claude/settings.json ]] || fail "it wrote the user's settings"
}

a_worker_gets_the_status_line_too() {
  mkdir -p "$HOME/.config/heel"
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  lead
  passes "$start" tests
  local settings; settings=$(session_settings feat-x-tests)
  equals "$(jq -c '[.statusLine.command, .preferredNotifChannel, .permissions.deny]' <<<"$settings")" \
    '["~/.config/heel/dashboard/status-line.sh","notifications_disabled",["AskUserQuestion"]]'
}

a_worker_starts_no_workers() {
  lead
  HEEL_WORKER=1 exits 1 "$start" more
  has "only a lead starts workers"
  nothing_started
}

# Sessions from before the change of names still use the old ones.
# start-worker.sh once started leads, and still does for a coordinator. For a lead a
# name with a slash is a slip.
a_name_with_a_slash_from_a_lead_is_refused() {
  lead
  exits 1 "$start" tests/exporter
  has "one short word"
  nothing_started
  ! git show-ref --verify --quiet refs/heads/tests/exporter || fail "it made the branch"
}

a_name_with_a_slash_from_a_coordinator_starts_a_lead() {
  lead web-coord/x web-coord
  passes "$start" fix/y
  has "lead fix-y: branch fix/y from origin/main"
}

wrong_calls_are_refused() {
  lead
  exits 2 "$start"; equals "$out" "usage: start-worker.sh <tab name> [--model <model>] [--effort <effort>]"
  exits 2 "$start" tests --nonsense
  exits 1 "$start" "my tests"; equals "$out" "start-worker: a tab name is one short word, such as tests or review: at most 15 of a-z, 0-9 and -"
  HERDR_ENV="" exits 1 "$start" docs; has "from inside a herdr pane"
  nothing_started
}

check starts_a_worker_in_a_named_tab
check a_worker_notifies_nobody_and_asks_only_its_lead
check a_worker_gets_the_status_line_too
check a_worker_starts_no_workers
check a_name_with_a_slash_from_a_lead_is_refused
check a_name_with_a_slash_from_a_coordinator_starts_a_lead
check wrong_calls_are_refused
finish
