#!/usr/bin/env bash
# dashboard/sidebar.sh, and the stages the report sends to herdr's sidebar
# shellcheck disable=SC2016  # the $names in single quotes are herdr's, not the shell's
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/screen.sh
source "$(dirname "$0")/screen.sh"

# --- The config ---

config() { config="$HOME/.config/herdr/config.toml"; mkdir -p "$(dirname "$config")"; printf '%s' "$1" >"$config"; }
sidebar() { passes "$root/dashboard/sidebar.sh" "$@"; }
# untouched <text>: the config still says that, and nothing was put beside it.
untouched() {
  equals "$(cat "$config")" "$1"
  equals "$(ls "$(dirname "$config")")" config.toml
}

without_write_it_only_shows_the_change() {
  config $'onboarding = false\n'
  sidebar
  has '[ui.sidebar.spaces]'; has 'sidebar_width = 28'; has "Nothing is changed yet"
  untouched "onboarding = false"
}

write_adds_it_after_the_users_lines_and_keeps_a_backup() {
  config $'onboarding = false\n\n[ui.sound]\nenabled = false'   # no newline at the end
  sidebar --write
  has "kept the old config as $config.before-co-herdr"; has "herdr server reload-config"
  equals "$(cat "$config.before-co-herdr")" $'onboarding = false\n\n[ui.sound]\nenabled = false'
  equals "$(head -n 6 "$config")" $'onboarding = false\n\n[ui.sound]\nenabled = false\n\n# co-herdr: names only, and under a lead what it waits on you for or how long it has worked, while the report runs.'
  grep -qF '{ token = "$need"' "$config" || fail "$(cat "$config")"
  cmp -s "$config" "$FAKE/checked" || fail "herdr checked something else"
  sidebar --write
  has "nothing to do"
  equals "$(grep -c 'sidebar_width' "$config")" 1
}

# before_working: the lines as they were before $working, with a setting of the user's own among them.
before_working() {
  config $'onboarding = false\n'; sidebar --write
  sed -e '/^  \["\$working"\],$/d' -e '/^row_gap = 1$/d' -e 's/ or how long it has worked,/,/' -e $'s/^sidebar_width = 28$/&\\\nsidebar_max_width = 60/' "$config" >"$T/old"
  rm "$config".*; cp "$T/old" "$config"
  if grep -q working "$config"; then fail "$(cat "$config")"; fi
}

lines_from_before_the_working_leads_are_updated() {
  before_working
  sidebar
  has "This would change in it"; has '["$working"]'; has "Nothing is changed yet"
  cmp -s "$config" "$T/old" || fail "changed without --write"
  sidebar --write
  has "updated the lines in"; has "herdr server reload-config"
  cmp -s "$config.before-co-herdr" "$T/old" || fail "no backup"
  cmp -s "$config" "$FAKE/checked" || fail "herdr checked something else"
  equals "$(diff "$T/old" "$config" | grep -c '^<')" 1   # only the comment
  equals "$(grep -A 1 -F '"$need"' "$config" | tail -n 1)" '  ["$working"],'
  equals "$(grep -A 1 -F '[ui.sidebar.agents]' "$config" | tail -n 1)" "row_gap = 1"
  grep -qx 'sidebar_max_width = 60' "$config" || fail "$(cat "$config")"
  sidebar --write
  has "nothing to do"
  # A space of the user's own stays.
  sed 's/^\[ui.sidebar.agents\]$/&\nrow_gap = 2/' "$T/old" | awk '{ gsub(/\\n/, "\n"); print }' >"$config"
  sidebar --write
  equals "$(grep row_gap "$config")" "row_gap = 2"
  # Also after rows that start at the first column, but not one of another table.
  config $'[ui.sidebar.agents]\nrows = [\n["workspace"],\n[{ token = "$need", fg = "#f00" }],\n]\nrow_gap = 2\n'
  sidebar --write
  equals "$(grep row_gap "$config")" "row_gap = 2"
  config $'[ui.sidebar.agents]\nrows = [\n[{ token = "$need", fg = "#f00" }],\n]\n[ui.sidebar.spaces]\nrow_gap = 2\n'
  sidebar --write
  equals "$(grep row_gap "$config")" $'row_gap = 1\nrow_gap = 2'
}

changed_lines_from_before_the_working_leads_are_left_alone() {
  config $'[ui.sidebar.agents]\nrows = [["workspace", "$need"]]\n'
  sidebar --write
  has "stays as it is"; has "by hand"; has '["$working"]'
  untouched $'[ui.sidebar.agents]\nrows = [["workspace", "$need"]]'
}

an_earlier_backup_is_kept() {
  config $'onboarding = false\n'
  echo mine >"$config.before-co-herdr"
  sidebar --write
  equals "$(cat "$config.before-co-herdr")" mine
  equals "$(cat "$config".before-co-herdr.*)" "onboarding = false"
}

a_config_that_is_a_link_stays_one() {
  config ""
  echo 'onboarding = false' >"$T/dotfile"; ln -sf "$T/dotfile" "$config"
  sidebar --write
  [[ -L $config ]] || fail "the link is gone"
  grep -qF 'sidebar_width' "$T/dotfile" || fail "$(cat "$T/dotfile")"
}

without_a_config_it_makes_one() {
  sidebar; [[ ! -e $HOME/.config ]] || fail "it wrote without --write"
  sidebar --write
  equals "$(head -n 2 "$HOME/.config/herdr/config.toml" | tail -n 1)" "[ui.sidebar.spaces]"
  HERDR_CONFIG_PATH="$T/other.toml" sidebar --write
  has "$T/other.toml"; [[ -e $T/other.toml ]] || fail "not where HERDR_CONFIG_PATH says"
}

ui_settings_of_the_users_own_are_left_alone() {
  local own
  for own in $'[ui]\nsidebar_width = 30' $'[ ui . sidebar . spaces ] # mine\nrow_gap = 1' '["ui"]' 'ui.sidebar_width = 30' 'ui = { sidebar_width = 30 }' $'[ui.sidebar.agents]\nrow_gap = 1' $'[theme.custom]\nred = "#f00"' $'[theme]\ncustom.red = "#f00"'; do
    config "$own"
    sidebar --write
    has "stays as it is"; has "by hand"; has 'sidebar_width = 28'
    untouched "$own"
  done
}

commented_out_settings_do_not_count() {
  config $'# [ui]\n# rows = [["$need"]]\n[ui.toast]\ndelivery = "off"\n'
  sidebar --write
  has "added the lines"
}

a_config_herdr_does_not_accept_is_not_written() {
  config $'onboarding = false\n'
  echo "unknown sidebar token" >"$FAKE/config-problem"
  exits 1 "$root/dashboard/sidebar.sh" --write
  has "unknown sidebar token"; has "by hand"
  untouched "onboarding = false"
}

the_command_passes_it_on() {
  exits 1 "$root/bin/coh" sidebar
  has "run co-herdr's install.sh again"
  mkdir -p "$HOME/.claude/co-herdr"; ln -s "$root/dashboard" "$HOME/.claude/co-herdr/dashboard"
  config $'onboarding = false\n'
  passes "$root/bin/coh" sidebar --write
  has "added the lines"
}

# --- What the report sends ---

# github <open|merged> <branch> <number> <check's end>
github() {
  jq -nc --arg state "$1" --arg branch "$2" --argjson number "$3" --arg end "$4" '{state: $state, branch: $branch,
    headRefName: $branch, number: $number, title: $branch, statusCheckRollup: [{conclusion: $end}]}' >>"$FAKE/pulls"
}
# told <workspace>: the lines sent for it, each once.
told() { jq -r --arg ws "$1" '.params | select(.workspace_id == $ws) | .tokens.stage // empty' "$FAKE/told" | sort -u; }

each_topic_gets_its_stages_on_one_line() {
  herdr_socket
  "$root/skills/coh-settings/settings.sh" --project app set Merge me >/dev/null
  topic w1 feat/a working; topic w2 feat/b blocked; topic w3 feat/c "done"; topic w4 feat/d idle; topic w5 feat/e "done"
  not_topics idle
  github open feat/c 3 SUCCESS; git config branch.feat/c.coordReview you
  github open feat/d 4 FAILURE; github merged feat/e 5 SUCCESS
  passes live report "$FAKE/ten"
  equals "$(told w2)" "! ◉─○─○─○─○"
  equals "$(told w3)" "✓ ●─●─●─◉─○ YOUR REVIEW"
  equals "$(told w4)" "· ●─●─✗─○─○"
  equals "$(told w5)" "✓ ●─●─●─●─●"
  equals "$(told w1)" "▸ ◉─○─○─○─○"
  equals "$(jq -r .params.workspace_id "$FAKE/told" | grep -c ws-)" 0
  equals "$(jq -c '[.method, .params.source, .params.ttl_ms]' "$FAKE/told" | sort -u)" '["pane.report_metadata","herdr-coord",15000]'$'\n''["workspace.report_metadata","herdr-coord",15000]'
}

# sent <pane>: the tokens sent for it, each once.
sent() { jq -c --arg pane "$1" '.params | select(.pane_id == $pane) | .tokens' "$FAKE/told" | sort -u; }

leads_say_what_they_wait_for_and_workers_are_marked() {
  herdr_socket
  "$root/skills/coh-settings/settings.sh" --project app set Merge you >/dev/null
  topic w1 feat/a working; topic w2 feat/b blocked; topic w3 feat/c idle; topic w4 feat/d working
  jq -nc '{workspace_id: "w4", tab_id: "w4:t2", pane_id: "w4:p2", name: "feat-d-docs", agent_status: "blocked"}' >>"$FAKE/agents"
  jq -nc '{workspace_id: "w9", tab_id: "w9:t1", pane_id: "w9:p1", name: "web-coord", agent_status: "blocked"}' >>"$FAKE/agents"
  github open feat/c 3 SUCCESS
  passes live report "$FAKE/ten"
  equals "$(sent w1:p1)" ""
  equals "$(sent w2:p1)" '{"need":"waits on you","first":"1"}'
  equals "$(sent w3:p1)" '{"need":"#3 for your review","first":"2"}'
  equals "$(sent w4:p1)" '{"need":"worker waits on you","first":"1"}'
  equals "$(sent w4:p2)" '{"role":"worker"}'
  equals "$(sent w9:p1)" '{"first":"1"}'
  equals "$(grep -c agent.view.set "$FAKE/told" || true)" 0
}

leads_that_work_are_listed_below_with_their_time() {
  herdr_socket
  config $'onboarding = false\n'; sidebar --write
  "$root/skills/coh-settings/settings.sh" --project app set Merge you >/dev/null
  topic w1 feat/a working; topic w2 feat/b working; topic w3 feat/c idle; topic w4 feat/d blocked
  topic w5 feat/e working; topic w6 feat/f idle; github open feat/f 6 SUCCESS
  jq -nc '{workspace_id: "w5", tab_id: "w5:t2", pane_id: "w5:p2", name: "feat-e-docs", agent_status: "blocked"}' >>"$FAKE/agents"
  jq -nc '{workspace_id: "w9", tab_id: "w9:t1", pane_id: "w9:p1", name: "web-coord", agent_status: "working"}' >>"$FAKE/agents"
  mkdir -p "$HOME/.claude/co-herdr/state"
  jq -nc --argjson now "$(/bin/date +%s)" '{"w1 feat-a working None": ($now - 725)}' >"$HOME/.claude/co-herdr/state/app.report.json"
  passes live report "$FAKE/told"
  equals "$(sent w1:p1)" '{"need":null,"first":null,"working":"working · 12m"}'
  equals "$(sent w2:p1)" '{"need":null,"first":null,"working":"working"}'
  equals "$(sent w3:p1)" ""
  equals "$(sent w4:p1)" '{"need":"waits on you","first":"1","working":null}'
  equals "$(sent w5:p1)" '{"need":"worker waits on you","first":"1","working":null}'
  equals "$(sent w6:p1)" '{"need":"#6 for your review","first":"2","working":null}'
  equals "$(sent w9:p1)" ""      # a coordinator only shows if it waits
  equals "$(told w1)" ""         # and no stages: these lines don't show them
}

a_review_without_a_pull_request_has_no_number() {
  herdr_socket; touch "$FAKE/not-github"
  topic w1 feat/a idle; git -C "$path" commit -q --allow-empty -m "feat: a"
  passes live report "$FAKE/told"
  has "not on GitHub"
  # Known to be elsewhere only once gh has said so, and its topics are asked for again 5 seconds later.
  live report "$T/done" >/dev/null & local screen=$!
  sleep 8; touch "$T/done"; wait "$screen"
  equals "$(sent w1:p1 | tail -n 1)" '{"need":"for your review","first":"2"}'
  [[ $(told w1) == *"· ●─◉─○ YOUR REVIEW"* ]] || fail "$(told w1)"
}

without_the_line_for_it_working_leads_are_not_listed() {
  herdr_socket
  before_working
  topic w1 feat/a working; topic w2 feat/b blocked
  passes live report "$FAKE/told"
  equals "$(sent w1:p1)" ""
  equals "$(sent w2:p1)" '{"need":"waits on you","first":"1"}'
}

a_worker_without_its_lead_shows_as_itself() {
  herdr_socket
  topic w1 feat/a blocked
  jq -c '.tab_id = "w1:t2" | .pane_id = "w1:p2" | .name = "feat-a-tests"' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  jq -nc --arg cwd "$path" '{pane_id: "w1:p1", workspace_id: "w1", tab_id: "w1:t1", label: null, cwd: $cwd, runs: ""}' >>"$FAKE/panes"
  passes live report "$FAKE/told"  # what it looks for is sent first
  equals "$(sent w1:p2)" '{"first":"1"}'
}

the_agents_list_is_only_changed_with_our_lines_in_the_config() {
  herdr_socket
  config $'onboarding = false\n'; sidebar --write
  topic w1 feat/a working
  passes live report "$FAKE/told"  # what it looks for is sent first
  equals "$(jq -c 'select(.method == "agent.view.set") | [.params.label, .params.filter.filters[0].filter.value, [.params.filter.filters[1].filters[].field], .params.sort[0].field.token, .params.sort[1]]' "$FAKE/told")" '["active","worker",[{"token":"first"},{"token":"working"},"status"],"first",{"field":"attention","order":"desc"}]'
}

a_hidden_report_stays_up_to_date() {
  herdr_socket
  topic w1 feat/a working
  touch "$FAKE/hidden"; : >"$FAKE/calls"
  live report "$T/done" >"$T/screen" & local screen=$!
  sleep 4
  [[ $(sent w1:p1) != *'"need":"'* ]] || fail "$(cat "$FAKE/told")"
  jq -c '.agent_status = "blocked"' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  "$root/skills/coh-settings/settings.sh" --project app set Merge me >/dev/null
  sleep 7; touch "$T/done"; wait "$screen"
  [[ $(sent w1:p1) == *'"need":"waits on you"'* ]] || fail "$(cat "$FAKE/told")"
  out=$(cat "$T/screen"); has "waits for your answer"
  not_called "herdr "   # all of it over the socket
}

github_out_of_reach_is_not_shown_as_a_stage() {
  herdr_socket
  topic w1 feat/a blocked
  github open feat/a 1 SUCCESS
  touch "$FAKE/gh-down"; git remote set-url origin https://github.com/example/app.git
  passes live report "$FAKE/told"
  equals "$(told w1)" "! ?─?─?─?"
}

only_one_report_of_a_repo_sends() {
  herdr_socket
  topic w1 feat/a idle
  live report "$FAKE/told" >/dev/null & local first=$!
  live report "$FAKE/told" >/dev/null & local second=$!
  wait "$first" "$second"
  equals "$(wc -l <"$FAKE/told" | tr -d ' ')" 1   # an unchanged line goes out every 5 seconds
  rm "$FAKE/told"
  passes live report "$FAKE/told"                 # and the next one can
  equals "$(told w1)" "· ◉─○─○─○"   # and no CI, as the project has none
}

a_herdr_without_it_is_not_asked_again_at_once() {
  herdr_socket '{"id":"stage","error":{"code":"invalid_request","message":"unknown variant"}}'
  topic w1 feat/a working
  passes live report "$FAKE/told"
  has "feat-a"
  equals "$(wc -l <"$FAKE/told" | tr -d ' ')" 1
}

once_and_a_folder_without_a_repository_send_nothing() {
  herdr_socket
  topic w1 feat/a working
  passes "$pane" report --once
  HERDR_WORKSPACE_ID=w1 passes live report "" --no-repo
  [[ ! -e $FAKE/told ]] || fail "sent: $(cat "$FAKE/told")"
}

check without_write_it_only_shows_the_change
check write_adds_it_after_the_users_lines_and_keeps_a_backup
check lines_from_before_the_working_leads_are_updated
check changed_lines_from_before_the_working_leads_are_left_alone
check an_earlier_backup_is_kept
check a_config_that_is_a_link_stays_one
check without_a_config_it_makes_one
check ui_settings_of_the_users_own_are_left_alone
check commented_out_settings_do_not_count
check a_config_herdr_does_not_accept_is_not_written
check the_command_passes_it_on
check each_topic_gets_its_stages_on_one_line
check leads_say_what_they_wait_for_and_workers_are_marked
check leads_that_work_are_listed_below_with_their_time
check a_review_without_a_pull_request_has_no_number
check without_the_line_for_it_working_leads_are_not_listed
check a_worker_without_its_lead_shows_as_itself
check the_agents_list_is_only_changed_with_our_lines_in_the_config
check a_hidden_report_stays_up_to_date
check github_out_of_reach_is_not_shown_as_a_stage
check only_one_report_of_a_repo_sends
check a_herdr_without_it_is_not_asked_again_at_once
check once_and_a_folder_without_a_repository_send_nothing
finish
