#!/usr/bin/env bash
# dashboard/sidebar.sh, and the stages the report sends to herdr's sidebar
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
  equals "$(head -n 6 "$config")" $'onboarding = false\n\n[ui.sound]\nenabled = false\n\n# co-herdr: names only, and under a lead what it waits on you for, while the report runs.'
  # shellcheck disable=SC2016  # $need is herdr's, not the shell's
  grep -qF '{ token = "$need"' "$config" || fail "$(cat "$config")"
  cmp -s "$config" "$FAKE/checked" || fail "herdr checked something else"
  sidebar --write
  has "nothing to do"
  equals "$(grep -c 'sidebar_width' "$config")" 1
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

# herdr_socket [<answer>]: a socket that writes each request to $FAKE/told, and answers. $FAKE/ten
# is there once it had ten.
herdr_socket() {
  local answer=${1:-}
  [[ -n $answer ]] || answer='{}'
  export HERDR_SOCKET_PATH="$T/s"
  python3 -I - "$T/s" "$FAKE/told" "$answer" "$FAKE/ten" <<'PY' &
import socket, sys
server = socket.socket(socket.AF_UNIX)
server.bind(sys.argv[1])
server.listen(20)
count = 0
while True:
    client, _ = server.accept()
    count += 1
    with client, open(sys.argv[2], 'ab') as told:
        told.write(client.makefile('rb').readline())
        told.flush()
        client.sendall(sys.argv[3].encode() + b'\n')
    if count == 10:
        open(sys.argv[4], 'w').close()
PY
  socket_pid=$!
  disown   # so bash doesn't report its end
  trap 'kill "$socket_pid"; rm -rf "$T"' EXIT
  while [[ ! -S $T/s ]]; do sleep 0.1; done
}
# topic <workspace> <branch> <status>
topic() {
  worktree "$2"; workspace "$1" "$path" "${2//\//-}"
  jq -nc --arg ws "$1" '{workspace_id: $ws, tab_id: "\($ws):t1", number: 1}' >>"$FAKE/tabs"
  jq -nc --arg ws "$1" --arg name "${2//\//-}" --arg status "$3" \
    '{workspace_id: $ws, tab_id: "\($ws):t1", pane_id: "\($ws):p1", name: $name, agent_status: $status}' >>"$FAKE/agents"
}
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

a_worker_without_its_lead_shows_as_itself() {
  herdr_socket
  topic w1 feat/a blocked
  jq -c '.tab_id = "w1:t2" | .pane_id = "w1:p2" | .name = "feat-a-tests"' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  jq -nc --arg cwd "$path" '{pane_id: "w1:p1", workspace_id: "w1", tab_id: "w1:t1", label: null, cwd: $cwd, runs: ""}' >>"$FAKE/panes"
  passes live report "$FAKE/ten"
  equals "$(sent w1:p2)" '{"first":"1"}'
}

the_agents_list_is_only_changed_with_our_lines_in_the_config() {
  herdr_socket
  config $'onboarding = false\n'; sidebar --write
  topic w1 feat/a working
  passes live report "$FAKE/ten"
  equals "$(jq -c 'select(.method == "agent.view.set") | [.params.label, .params.filter.filters[0].filter.value, [.params.filter.filters[1].filters[].field], .params.sort[0].field.token]' "$FAKE/told")" '["need you","worker",[{"token":"first"},"status"],"first"]'
}

github_out_of_reach_is_not_shown_as_a_stage() {
  herdr_socket
  topic w1 feat/a blocked
  github open feat/a 1 SUCCESS
  touch "$FAKE/gh-down"
  passes live report "$FAKE/told"
  equals "$(told w1)" "! ?─?─?─?─?"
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
  equals "$(told w1)" "· ◉─○─○─○─○"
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
check an_earlier_backup_is_kept
check a_config_that_is_a_link_stays_one
check without_a_config_it_makes_one
check ui_settings_of_the_users_own_are_left_alone
check commented_out_settings_do_not_count
check a_config_herdr_does_not_accept_is_not_written
check the_command_passes_it_on
check each_topic_gets_its_stages_on_one_line
check leads_say_what_they_wait_for_and_workers_are_marked
check a_worker_without_its_lead_shows_as_itself
check the_agents_list_is_only_changed_with_our_lines_in_the_config
check github_out_of_reach_is_not_shown_as_a_stage
check only_one_report_of_a_repo_sends
check a_herdr_without_it_is_not_asked_again_at_once
check once_and_a_folder_without_a_repository_send_nothing
finish
