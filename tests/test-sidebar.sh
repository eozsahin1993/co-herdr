#!/usr/bin/env bash
# dashboard/sidebar.sh, and that the report sends what its lines show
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

# With the lines that this script writes, and over a real socket. All that it sends, and when, is in Rust tests in
# dashboard/src/tests/sidebar.rs.
what_the_report_sends_is_what_our_lines_show() {
  herdr_socket; animations_are off
  config $'onboarding = false\n'; sidebar --write
  topic w1 feat/a working; topic w2 feat/b blocked
  passes "$pane" report --once
  [[ ! -e $FAKE/told ]] || fail "--once sent: $(cat "$FAKE/told")"
  passes clicks wrote 1 '"pane_id":"w1:p1"' "$FAKE/told" wrote 1 '"pane_id":"w2:p1"' "$FAKE/told" term
  sent() { jq -c --arg pane "$1" '.params | select(.pane_id == $pane) | [.tokens, .state_labels]' "$FAKE/told" | sort -u; }
  equals "$(sent w1:p1)" '[{"first":null,"working":"working","project":"app"},null]'
  equals "$(sent w2:p1)" '[{"first":"1","working":null,"project":"app"},{"blocked":"waits on you"}]'
  # The agents list changes only with our lines in the config.
  equals "$(jq -c 'select(.method == "agent.view.set") | [.params.label, .params.filter.filters[0].filter.value, [.params.filter.filters[1].filters[].field], .params.sort[0].field.token, .params.sort[1]]' "$FAKE/told")" '["active","worker",[{"token":"first"},{"token":"working"},"status"],"first",{"field":"attention","order":"desc"}]'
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
check what_the_report_sends_is_what_our_lines_show
finish
