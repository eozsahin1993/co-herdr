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
  has '[ui.sidebar.spaces]'; has 'sidebar_width = 32'; has "Nothing is changed yet"
  untouched "onboarding = false"
}

write_adds_it_after_the_users_lines_and_keeps_a_backup() {
  config $'onboarding = false\n\n[ui.sound]\nenabled = false'   # no newline at the end
  sidebar --write
  has "kept the old config as $config.before-co-herdr"; has "herdr server reload-config"
  equals "$(cat "$config.before-co-herdr")" $'onboarding = false\n\n[ui.sound]\nenabled = false'
  equals "$(head -n 6 "$config")" $'onboarding = false\n\n[ui.sound]\nenabled = false\n\n# co-herdr: names only, and under a lead what it waits on you for or how long it has worked, while the report runs.'
  grep -qF '{ token = "state_text"' "$config" || fail "$(cat "$config")"
  if grep -qF 'fg =' "$config"; then fail "a fixed color doesn't follow herdr's theme: $(cat "$config")"; fi
  cmp -s "$config" "$FAKE/checked" || fail "herdr checked something else"
  sidebar --write
  has "nothing to do"
  equals "$(grep -c 'sidebar_width' "$config")" 1
}

need='  [{ token = "$need", fg = "#f7768e", rules = [{ contains = "review", fg = "#e0af68" }] }],'
machine='  ["state_icon", { token = "workspace", bold = true }, { token = "machine", dim = true, rules = [{ equals = "Local", hide = true }] }],'
# before_project: the lines as they were with the machine behind the name in a narrower sidebar, with a setting of the user's among them. In $T/old too.
before_project() {
  config $'onboarding = false\n'; sidebar --write
  MACHINE=$machine awk '/"\$project"/ { print ENVIRON["MACHINE"]; next } /^sidebar_width = 32$/ { print "sidebar_width = 28"; print "sidebar_max_width = 60"; next } { print }' "$config" >"$T/old"
  rm "$config".*; cp "$T/old" "$config"
  if grep -qF '$project' "$config" || ! grep -qF '"machine"' "$config"; then fail "$(cat "$config")"; fi
}
# fixed_colors: the same from when they had colors of their own.
fixed_colors() {
  before_project
  NEED=$need awk '/token = "state_text"/ { print ENVIRON["NEED"]; next } { print }' "$config" >"$T/old"
  cp "$T/old" "$config"
  if grep -q state_text "$config" || ! grep -qF '"$need"' "$config"; then fail "$(cat "$config")"; fi
}
# before_working: the same from before $working.
before_working() {
  fixed_colors
  sed -e '/^  \["\$working"\],$/d' -e '/^row_gap = 1$/d' -e 's/ or how long it has worked,/,/' "$config" >"$T/old"
  cp "$T/old" "$config"
  if grep -q working "$config"; then fail "$(cat "$config")"; fi
}
status_row() { grep -c '^  \[{ token = "state_text", rules = \[.* }\],  # in place of \$need$' "$config"; }

lines_with_fixed_colors_are_updated() {
  fixed_colors
  sidebar
  has "This would change in it"; has 'state_text'; has "Nothing is changed yet"
  cmp -s "$config" "$T/old" || fail "changed without --write"
  sidebar --write
  has "updated the lines in"; has "coh layout"; has "herdr server reload-config"
  cmp -s "$config.before-co-herdr" "$T/old" || fail "no backup"
  cmp -s "$config" "$FAKE/checked" || fail "herdr checked something else"
  equals "$(diff "$T/old" "$config" | grep '^[<>]' | cut -c 1-24)" $'<   ["state_icon", { tok\n<   [{ token = "$need", \n>   ["state_icon", { tok\n>   [{ token = "state_te\n< sidebar_width = 28\n> sidebar_width = 32'
  equals "$(status_row)" 1
  sidebar --write
  has "nothing to do"
  # Colors that were changed by hand since, as for another theme, are still in a line of ours.
  sed 's/#f7768e/#F00/' "$T/old" >"$config"
  sidebar --write
  equals "$(status_row)" 1
}

lines_from_before_the_working_leads_are_updated() {
  before_working
  sidebar --write
  cmp -s "$config.before-co-herdr" "$T/old" || fail "no backup"
  equals "$(diff "$T/old" "$config" | grep -c '^<')" 4   # only the comment, the names, the row with $need, and the width
  equals "$(status_row)" 1
  equals "$(grep -A 1 -F 'state_text' "$config" | tail -n 1)" '  ["$working"],'
  equals "$(grep -A 1 -F '[ui.sidebar.agents]' "$config" | tail -n 1)" "row_gap = 1"
  grep -qx 'sidebar_max_width = 60' "$config" || fail "$(cat "$config")"
  sidebar --write
  has "nothing to do"
  # A space of the user's own stays.
  sed 's/^\[ui.sidebar.agents\]$/&\nrow_gap = 2/' "$T/old" | awk '{ gsub(/\\n/, "\n"); print }' >"$config"
  sidebar --write
  equals "$(grep row_gap "$config")" "row_gap = 2"
  # Also after rows that start at the first column, but not one of another table.
  config $'[ui.sidebar.agents]\nrows = [\n["workspace"],\n'"${need#  }"$'\n]\nrow_gap = 2\n'
  sidebar --write
  equals "$(grep row_gap "$config")" "row_gap = 2"
  config $'[ui.sidebar.agents]\nrows = [\n'"${need#  }"$'\n]\n[ui.sidebar.spaces]\nrow_gap = 2\n'
  sidebar --write
  equals "$(grep row_gap "$config")" $'row_gap = 1\nrow_gap = 2'
}

the_project_takes_the_place_of_the_machine_once() {
  before_project
  sidebar --update --dry-run
  has "This would change in it"; untouched "$(cat "$T/old")"
  sidebar --update
  has "updated the lines in"; has "the project is now behind the name"; lacks "colors of herdr"
  cmp -s "$config.before-co-herdr" "$T/old" || fail "no backup"
  equals "$(diff "$T/old" "$config" | grep '^[<>]')" "< $machine"$'\n''>   ["state_icon", { token = "workspace", bold = true }, "$project"],'$'\n''< sidebar_width = 28'$'\n''> sidebar_width = 32'
  sidebar --update; equals "$out" ""
  sidebar --write; has "nothing to do"
  equals "$(find "$(dirname "$config")" -type f | wc -l | tr -d ' ')" 2
  # Another width of the user's own stays.
  rm "$config".*; sed 's/^sidebar_width = 28$/sidebar_width = 40/' "$T/old" >"$config"
  sidebar --update; has "updated the lines in"
  equals "$(grep '^sidebar_width' "$config")" "sidebar_width = 40"
  # Lines that end as on Windows are ours too, and keep their ends.
  rm "$config".*; awk '{ printf "%s\r\n", $0 }' "$T/old" >"$config"
  sidebar --update; has "updated the lines in"
  equals "$(tr -d '\r' <"$config" | grep -cxF -e '  ["state_icon", { token = "workspace", bold = true }, "$project"],' -e 'sidebar_width = 32')" 2
  equals "$(grep -c $'\r$' "$config")" "$(wc -l <"$config" | tr -d ' ')"
  sidebar --write; has "nothing to do"
  # A row that the user changed stays, and so does ours with the machine put back behind the project.
  local own; rm "$config".*
  for own in '["state_icon", "workspace", "machine"],' '  ["state_icon", { token = "workspace", bold = true }, "$project", { token = "machine", rules = [{ equals = "Local", hide = true }] }],' "  # $machine"; do
    OWN=$own MACHINE=$machine awk '$0 == ENVIRON["MACHINE"] { print ENVIRON["OWN"]; next } { print }' "$T/old" >"$config"
    cp "$config" "$T/own"
    sidebar --update; equals "$out" ""
    sidebar --write; untouched "$(cat "$T/own")"
    if [[ $own == *'$project'* ]]; then has "nothing to do"; else has "stays as it is"; has '"$project"],'; lacks "nothing to do"; fi
  done
}

changed_lines_are_left_alone() {
  local own
  for own in $'[ui.sidebar.agents]\nrows = [["workspace", "$need"]]' \
    $'[ui.sidebar.agents]\nrows = [\n  [{ token = "$need", fg = "#f7768e", bold = true, rules = [{ contains = "review", fg = "#e0af68" }] }],\n]' \
    $'[ui.sidebar.agents]\nrows = [\n'"$need"$'\n  ["$need"],\n]'; do
    config "$own"
    sidebar --write
    has "stays as it is"; has "by hand"; has 'token = "state_text"'; has '["$working"]'
    untouched "$own"
  done
}

an_update_only_puts_lines_of_ours_right() {
  local own
  for own in "" "onboarding = false" $'[ui]\nsidebar_width = 30' $'[ui.sidebar.agents]\nrows = [["state_text"]]'; do
    config "$own"
    sidebar --update; equals "$out" ""
    sidebar --update --dry-run; equals "$out" ""
    untouched "$own"
  done
  rm -r "$HOME/.config"
  sidebar --update; equals "$out" ""; [[ ! -e $HOME/.config ]] || fail "it made a config"
  fixed_colors
  sidebar --update --dry-run
  has "This would change in it"; untouched "$(cat "$T/old")"
  sidebar --update
  has "updated the lines in"; equals "$(status_row)" 1
  cmp -s "$config.before-co-herdr" "$T/old" || fail "no backup"
  sidebar --update; equals "$out" ""
  equals "$(find "$(dirname "$config")" -type f | wc -l | tr -d ' ')" 2
  exits 2 "$root/dashboard/sidebar.sh" --update more
}

a_read_only_config_is_said_so_and_gets_no_backup() {
  [[ $(id -u) != 0 ]] || return 0   # root may write anything
  before_working; chmod 444 "$config"
  sidebar --update
  has "$config is read-only, so nothing is changed"; has 'token = "state_text"'; has '["$working"]'; lacks "ermission denied"
  untouched "$(cat "$T/old")"
  exits 1 "$root/dashboard/sidebar.sh" --write
  has "is read-only"; untouched "$(cat "$T/old")"
  # Through a link, and where only the backup can't be made.
  chmod 644 "$config"; mv "$config" "$T/dotfile"; chmod 444 "$T/dotfile"; ln -s "$T/dotfile" "$config"
  sidebar --update; has "is read-only"; untouched "$(cat "$T/old")"
  rm "$config"; cp "$T/old" "$config"; chmod 555 "$(dirname "$config")"
  sidebar --update; has "the folder of $config is read-only"; lacks "ermission denied"
  chmod 755 "$(dirname "$config")"; untouched "$(cat "$T/old")"
  # Without lines of ours there is nothing to say, and to add them there is.
  config "onboarding = false"; chmod 444 "$config"
  sidebar --update; equals "$out" ""
  exits 1 "$root/dashboard/sidebar.sh" --write
  has "is read-only"; has "sidebar_width = 32"; untouched "onboarding = false"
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
    has "stays as it is"; has "by hand"; has 'sidebar_width = 32'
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

remove_takes_out_only_our_lines() {
  config $'onboarding = false\n\n[ui.sound]\nenabled = false\n'
  local before; before=$(cat "$config")
  sidebar --remove; untouched "$before"
  sidebar --write; echo '# mine' >>"$config"
  sidebar --remove
  equals "$(cat "$config")" "$before"$'\n# mine'
}

the_command_passes_it_on() {
  exits 1 "$root/bin/coh" sidebar
  has "run co-herdr's install.sh again"
  mkdir -p "$HOME/.config/heel"; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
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
  github open feat/c 3 SUCCESS; passed feat/c; git config branch.feat/c.coordReview you
  github open feat/d 4 FAILURE; github merged feat/e 5 SUCCESS
  passes live report "$FAKE/ten"
  equals "$(told w2)" "! ◉─○─○─○─○"
  equals "$(told w3)" "✓ ●─●─●─●─○ YOUR REVIEW"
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
  github open feat/c 3 SUCCESS; passed feat/c
  passes live report "$FAKE/ten"
  equals "$(sent w1:p1)" ""
  equals "$(sent w2:p1)" '{"need":"waits on you","first":"1"}'
  equals "$(sent w3:p1)" '{"need":"#3 for your review","first":"2"}'
  equals "$(sent w4:p1)" '{"need":"worker waits on you","first":"1"}'
  equals "$(sent w4:p2)" '{"role":"worker"}'
  equals "$(sent w9:p1)" '{"first":"1"}'
  equals "$(grep -c agent.view.set "$FAKE/told" || true)" 0
}

lines_with_fixed_colors_still_get_what_they_ask_for() {
  herdr_socket
  fixed_colors
  "$root/skills/coh-settings/settings.sh" --project app set Merge you >/dev/null
  topic w1 feat/a working; topic w2 feat/b working; topic w3 feat/c idle; topic w4 feat/d blocked
  topic w5 feat/e working; topic w6 feat/f idle; github open feat/f 6 SUCCESS; passed feat/f
  jq -nc '{workspace_id: "w5", tab_id: "w5:t2", pane_id: "w5:p2", name: "feat-e-docs", agent_status: "blocked"}' >>"$FAKE/agents"
  jq -nc '{workspace_id: "w9", tab_id: "w9:t1", pane_id: "w9:p1", name: "web-coord", agent_status: "working"}' >>"$FAKE/agents"
  mkdir -p "$HOME/.config/heel/state"
  jq -nc --argjson now "$(/bin/date +%s)" '{"w1 feat-a working None": ($now - 725)}' >"$HOME/.config/heel/state/app.report.json"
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
  topic w1 feat/a idle; git -C "$path" commit -q --allow-empty -m "feat: a"; passed feat/a
  passes live report "$FAKE/told"
  has "not on GitHub"
  # Known to be elsewhere only once gh has said so, and its topics are asked for again 5 seconds later.
  live report "$T/done" >/dev/null & local screen=$!
  sleep 8; touch "$T/done"; wait "$screen"
  equals "$(sent w1:p1 | tail -n 1)" '{"need":"for your review","first":"2"}'
  [[ $(told w1) == *"· ●─●─○ YOUR REVIEW"* ]] || fail "$(told w1)"
}

# words <pane>: the words for its status that herdr has now. What says nothing of them leaves them as they are.
words() { jq -c --arg pane "$1" '.params | select(.pane_id == $pane and (.state_labels or .clear_state_labels)) | .state_labels // "none"' "$FAKE/told" | jq -cS . | tail -n 1; }

what_a_lead_waits_for_are_herdrs_words_for_its_status() {
  herdr_socket
  config $'onboarding = false\n'; sidebar --write
  "$root/skills/coh-settings/settings.sh" --project app set Merge you >/dev/null
  topic w1 feat/a working; topic w2 feat/b blocked; topic w3 feat/c idle; topic w4 feat/d "done"; topic w5 feat/e working
  github open feat/d 6 SUCCESS; passed feat/d
  jq -nc '{workspace_id: "w5", tab_id: "w5:t2", pane_id: "w5:p2", name: "feat-e-docs", agent_status: "working"},
    {workspace_id: "w5", tab_id: "w5:t3", pane_id: "w5:p3", name: "feat-e-tests", agent_status: "blocked"},
    {workspace_id: "w9", tab_id: "w9:t1", pane_id: "w9:p1", name: "web-coord", agent_status: "blocked"}' >>"$FAKE/agents"
  passes live report "$FAKE/ten"
  equals "$(sent w1:p1)$(words w1:p1)" '{"first":null,"working":"working","project":"app"}"none"'
  equals "$(sent w2:p1)$(words w2:p1)" '{"first":"1","working":null,"project":"app"}{"blocked":"waits on you"}'
  equals "$(sent w3:p1)" ""
  # In the color of its dot: teal while nobody has looked, then green.
  equals "$(sent w4:p1)$(words w4:p1)" '{"first":"2","working":null,"project":"app"}{"done":"#6 for your review","idle":"#6 for your review"}'
  # A worker that waits is on the list itself, red, in place of its lead that works.
  equals "$(sent w5:p1 | sort -u)" ""
  equals "$(sent w5:p2)" '{"role":"worker"}'
  equals "$(sent w5:p3)$(words w5:p3)" '{"first":"1","role":null,"project":"app"}{"blocked":"worker waits on you"}'
  equals "$(sent w9:p1)$(words w9:p1)" '{"first":"1"}'
  # What is over is taken back, but only from agents of this project: the last one may have words of another's report.
  equals "$(jq -c '.params | select(.pane_id != null and .pane_id != "w9:p1") | (.state_labels == null) == (.clear_state_labels == true)' "$FAKE/told" | sort -u)" true
  equals "$(clears)" $'w1:p1\nw5:p2'
}

# clears: the panes whose words for their status were taken back.
clears() { jq -r '.params | select(.clear_state_labels) | .pane_id' "$FAKE/told" | sort -u; }

two_projects_leave_each_others_words_alone() {
  export XDG_CONFIG_HOME="$HOME/.config" HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml"
  herdr_socket
  config $'onboarding = false\n'; sidebar --write
  topic w1 feat/a blocked; topic w2 feat/b working
  # Another project, with a worker that waits, and an agent that is in neither of them.
  git clone -q "$T/origin.git" "$T/code/web"
  (cd "$T/code/web" && repo=$PWD && topic w3 feat/c blocked && topic w4 feat/d working)
  jq -nc '{workspace_id: "w4", tab_id: "w4:t2", pane_id: "w4:p2", name: "feat-d-tests", agent_status: "blocked"},
    {workspace_id: "w9", tab_id: "w9:t1", pane_id: "w9:p1", name: "notes", agent_status: "blocked"}' >>"$FAKE/agents"
  live report "$T/app-done" >/dev/null & local app=$!
  (cd "$T/code/web" && live report "$T/web-done" >/dev/null) & local web=$!
  both_said() { [[ -e $FAKE/told && $(words w1:p1)$(words w3:p1)$(words w4:p2) == '{"blocked":"waits on you"}{"blocked":"waits on you"}{"blocked":"worker waits on you"}' ]]; }
  for _ in {1..100}; do ! both_said || break; sleep 0.1; done
  sleep 6   # each line goes out again every 5 seconds
  # One of them ends: the other goes on for its own, and doesn't touch what is left of the first.
  touch "$T/web-done"; wait "$web"; local before; before=$(wc -l <"$FAKE/told")
  sleep 6; touch "$T/app-done"; wait "$app"
  both_said || fail "$(cat "$FAKE/told")"
  equals "$(clears)" w2:p1
  equals "$(tail -n +$((before + 1)) "$FAKE/told" | jq -r '.params | select(.state_labels) | .pane_id' | sort -u)" w1:p1
  # Both say of every agent that waits that it goes on top, also of the one in neither.
  equals "$(sent w9:p1)" '{"first":"1"}'
  # A lead's project is that of its own report, also on the worker that waits in its place.
  project_of() { jq -r --arg pane "$1" '.params | select(.pane_id == $pane) | .tokens.project // empty' "$FAKE/told" | sort -u; }
  equals "$(project_of w1:p1) $(project_of w2:p1) $(project_of w3:p1) $(project_of w4:p2)" "app app web web"
  equals "$(project_of w4:p1)$(project_of w9:p1)" ""
  (( $(jq -c '.params | select(.pane_id == "w9:p1")' "$FAKE/told" | wc -l) >= 4 )) || fail "$(cat "$FAKE/told")"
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
check lines_with_fixed_colors_are_updated
check lines_from_before_the_working_leads_are_updated
check the_project_takes_the_place_of_the_machine_once
check changed_lines_are_left_alone
check an_update_only_puts_lines_of_ours_right
check a_read_only_config_is_said_so_and_gets_no_backup
check an_earlier_backup_is_kept
check a_config_that_is_a_link_stays_one
check without_a_config_it_makes_one
check ui_settings_of_the_users_own_are_left_alone
check commented_out_settings_do_not_count
check a_config_herdr_does_not_accept_is_not_written
check remove_takes_out_only_our_lines
check the_command_passes_it_on
check each_topic_gets_its_stages_on_one_line
check leads_say_what_they_wait_for_and_workers_are_marked
check a_review_without_a_pull_request_has_no_number
check lines_with_fixed_colors_still_get_what_they_ask_for
check what_a_lead_waits_for_are_herdrs_words_for_its_status
check two_projects_leave_each_others_words_alone
check without_the_line_for_it_working_leads_are_not_listed
check a_worker_without_its_lead_shows_as_itself
check the_agents_list_is_only_changed_with_our_lines_in_the_config
check a_hidden_report_stays_up_to_date
check github_out_of_reach_is_not_shown_as_a_stage
check only_one_report_of_a_repo_sends
check a_herdr_without_it_is_not_asked_again_at_once
check once_and_a_folder_without_a_repository_send_nothing
finish
