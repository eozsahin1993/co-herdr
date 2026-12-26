#!/usr/bin/env bash
# skills/kickoff/start-helper.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/kickoff/start-helper.sh"
setting() { "$root/skills/coord-settings/settings.sh" --project app set "$1" "$2" >/dev/null; }
nothing_started() { not_called "tab create"; not_called "agent start"; }

# lead [<branch>] [<label>]: be the working lead of a topic, in its worktree.
lead() {
  worktree "${1:-feat/x}"
  local name; name=$(basename "$path")
  workspace w1 "$path" "${2:-$name}" working; agent w1 "$name" working
  cd "$path" || exit 1
  export HERDR_WORKSPACE_ID=w1 HERDR_PANE_ID=w1
}

starts_a_helper_in_a_named_tab() {
  lead
  passes "$start" tests
  has "helper feat-x-tests: tab tNew (tests), pane pNew, permissions auto, model default"
  has "herdr tab close tNew"
  called "herdr tab create --workspace w1 --cwd $path --label tests --env HERDR_COORD_HELPER=1 --no-focus"
  called "herdr agent start feat-x-tests --kind claude --pane pNew -- --permission-mode auto "
}

a_helper_notifies_nobody_and_asks_only_its_lead() {
  lead
  passes "$start" tests
  # The fake writes the arguments as one line, with the settings last.
  local settings; settings=$(sed -n 's/^herdr agent start .* --settings //p' "$FAKE/calls")
  equals "$(jq -c '[.preferredNotifChannel, .agentPushNotifEnabled, .inputNeededNotifEnabled, .permissions.deny]' <<<"$settings")" \
    '["notifications_disabled",false,false,["AskUserQuestion"]]'
  [[ ! -e $HOME/.claude/settings.json ]] || fail "it wrote the user's settings"
}

a_helper_gets_the_status_line_too() {
  mkdir -p "$HOME/.claude/herdr-coord"
  ln -s "$root/dashboard" "$HOME/.claude/herdr-coord/dashboard"
  lead
  passes "$start" tests
  local settings; settings=$(sed -n 's/^herdr agent start .* --settings //p' "$FAKE/calls")
  equals "$(jq -c '[.statusLine.command, .preferredNotifChannel, .permissions.deny]' <<<"$settings")" \
    '["~/.claude/herdr-coord/dashboard/status-line.sh","notifications_disabled",["AskUserQuestion"]]'
}

every_set_of_settings_goes_into_one_flag() {
  lead
  # shellcheck disable=SC2016  # for the script it runs, not this one
  passes bash -c 'source "$1"; model=""; start_claude feat-x-tests p1 "{\"a\": {\"b\": 1}}" "{\"a\": {\"c\": 2}}"' _ "$root/skills/kickoff/worker.sh"
  called '-- --permission-mode auto --settings {"a":{"b":1,"c":2}}'
}

a_name_like_a_coordinators_is_refused() {
  lead
  exits 1 "$start" coord
  has "is a coordinator's"
  exits 1 "$start" web-coord
  nothing_started
}

a_helper_starts_no_helpers() {
  lead
  HERDR_COORD_HELPER=1 exits 1 "$start" more
  has "only a lead starts helpers"
  nothing_started
}

only_a_lead_starts_helpers() {
  lead web-coord/x web-coord
  exits 1 "$start" tests
  has "only the lead of a topic starts helpers"
  cd "$repo" || exit 1
  HERDR_WORKSPACE_ID=wMain exits 1 "$start" tests
  has "only the lead of a topic starts helpers"
  nothing_started
}

the_lead_and_its_helpers_count_toward_the_limit() {
  lead; setting Workers 2
  passes "$start" tests
  agent w1 feat-x-tests working
  : >"$FAKE/calls"
  exits 1 "$start" docs
  has "2 workers are already busy"
  nothing_started
}

helpers_get_the_projects_permission_mode_and_model() {
  lead; setting Permissions manual; setting "Worker model" sonnet
  passes "$start" tests
  has "permissions manual, model sonnet"
  called "--permission-mode manual --model sonnet --settings"
}

a_model_for_one_helper_beats_the_setting() {
  lead; setting "Worker model" sonnet
  passes "$start" tests --model opus
  called "--model opus"; not_called "--model sonnet"
}

a_long_lead_name_is_cut_to_fit() {
  lead feat/a-slug-much-longer-than-asked
  passes "$start" tests
  called "agent start feat-a-slug-much-longer-th-tests "
}

wrong_calls_are_refused() {
  lead
  exits 2 "$start"; exits 2 "$start" tests --nonsense
  local bad; for bad in Tests "my tests" a-name-that-is-too-long; do exits 1 "$start" "$bad"; has "one short word"; done
  agent w1 feat-x-tests idle
  exits 1 "$start" tests; has "already named feat-x-tests"
  HERDR_ENV="" exits 1 "$start" docs; has "from inside a herdr pane"
  nothing_started
}

check starts_a_helper_in_a_named_tab
check a_helper_notifies_nobody_and_asks_only_its_lead
check a_helper_gets_the_status_line_too
check every_set_of_settings_goes_into_one_flag
check a_name_like_a_coordinators_is_refused
check a_helper_starts_no_helpers
check only_a_lead_starts_helpers
check the_lead_and_its_helpers_count_toward_the_limit
check helpers_get_the_projects_permission_mode_and_model
check a_model_for_one_helper_beats_the_setting
check a_long_lead_name_is_cut_to_fit
check wrong_calls_are_refused
finish
