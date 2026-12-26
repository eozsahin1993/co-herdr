#!/usr/bin/env bash
# skills/coord-settings/settings.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

settings="$root/skills/coord-settings/settings.sh"
file() { echo "$HOME/.claude/herdr-coord/projects/app.md"; }
lines() { grep '^- ' "$(file)"; }

set_then_get() {
  passes "$settings" set Review thorough
  passes "$settings" get Review
  equals "$out" thorough
}

set_replaces_only_its_own_line() {
  passes "$settings" set Review skim
  passes "$settings" set Workers 2
  passes "$settings" add 'Review: the old way is a line of its own'
  passes "$settings" set 'Review by' me
  passes "$settings" set Workers 3
  equals "$(lines)" "- Review: skim
- Workers: 3
- Review: the old way is a line of its own
- Review by: me"
}

# awk -v would turn \n into a line break and \t into a tab.
a_value_keeps_its_backslashes() {
  local value='grep "\bfoo\n\t\\" C:\new\table & done'
  passes "$settings" set Setup "$value"
  passes "$settings" get Setup
  equals "$out" "$value"
  passes "$settings" set Setup "$value again"
  passes "$settings" get Setup
  equals "$out" "$value again"
  equals "$(lines | wc -l | tr -d ' ')" 1
}

an_added_line_keeps_its_backslashes_and_percents() {
  passes "$settings" add 'use printf "%s\n" & never echo'
  equals "$(lines)" '- use printf "%s\n" & never echo'
}

other_lines_with_backslashes_survive_a_set_and_a_remove() {
  passes "$settings" add 'split on \t'
  passes "$settings" set Review skim
  passes "$settings" remove Review
  equals "$(lines)" '- split on \t'
}

a_key_with_a_backslash_matches_only_itself() {
  passes "$settings" add 'a\tb: one'
  passes "$settings" get 'a\tb'
  equals "$out" one
  passes "$settings" remove 'a\tb'
  equals "$(lines)" ""
}

add_works_again_when_the_file_exists() {
  passes "$settings" add one
  passes "$settings" add two
  equals "$(lines)" "- one
- two"
}

remove_takes_out_one_setting() {
  passes "$settings" set Review skim
  passes "$settings" set Merge me
  passes "$settings" remove Review
  equals "$(lines)" "- Merge: me"
}

get_of_a_missing_setting_is_empty_and_no_error() {
  passes "$settings" get Review
  equals "$out" ""
  passes "$settings" set Merge me
  passes "$settings" get Review
  equals "$out" ""
}

show_and_path_name_the_projects_file() {
  passes "$settings" path
  equals "$out" "$(file)"
  passes "$settings" show
  has "no settings yet for app"
  passes "$settings" set Merge me
  passes "$settings" show
  has "- Merge: me"
}

a_worktree_shares_its_repos_settings() {
  passes "$settings" set Merge me
  worktree feat/x
  cd "$path" || exit 1
  passes "$settings" get Merge
  equals "$out" me
}

project_flag_picks_another_project() {
  passes "$settings" --project other set Merge me
  [[ ! -e $(file) ]] || fail "it wrote app's settings"
  passes "$settings" --project other get Merge
  equals "$out" me
}

next_up_is_a_list_of_its_own() {
  passes "$settings" next
  equals "$out" "nothing next up"
  [[ ! -e $(file) ]] || fail "looking at it made a file"
  passes "$settings" next add 'Merge: should leads do it? 50% \n'
  passes "$settings" next add 'two
lines'
  passes "$settings" next
  equals "$out" '1. Merge: should leads do it? 50% \n
2. two lines'
  passes "$settings" next remove 1
  has "1. Merge: should leads"
  passes "$settings" next
  equals "$out" "1. two lines"
}

# An idea that reads like a setting must not become one.
settings_and_next_up_stay_apart() {
  passes "$settings" set Review skim
  passes "$settings" next add 'Merge: me, some day'
  passes "$settings" get Merge
  equals "$out" ""
  passes "$settings" set Merge you
  passes "$settings" add 'Setup: npm ci'
  passes "$settings" remove Merge
  passes "$settings" set Workers 2
  equals "$(tail -n +5 "$(file)")" "- Review: skim
- Setup: npm ci
- Workers: 2

## Next up

- Merge: me, some day"
}

next_up_may_have_the_users_own_part_below() {
  passes "$settings" next add one
  printf '\n## Mine\n\n- PRs: stacked\n' >>"$(file)"
  passes "$settings" next add two
  passes "$settings" get PRs
  equals "$out" stacked
  passes "$settings" next
  equals "$out" "1. one
2. two"
}

a_linked_settings_file_stays_a_link() {
  mkdir -p "$(dirname "$(file)")"
  : >"$T/dotfile"; ln -s "$T/dotfile" "$(file)"
  passes "$settings" add one
  passes "$settings" set Review skim
  passes "$settings" next add two
  [[ -L $(file) ]] || fail "the link is gone"
  equals "$(grep -c '^- ' "$T/dotfile")" 3
}

wrong_calls_print_the_usage() {
  exits 2 "$settings"
  exits 2 "$settings" get
  exits 2 "$settings" set Review
  exits 2 "$settings" set 'Bad:Key' x
  exits 2 "$settings" remove Review
  has "settings.sh remove <Key>"
  has "settings.sh next remove <n>"
  exits 2 "$settings" next add
  exits 2 "$settings" next remove x
  exits 1 "$settings" next remove 1
}

check set_then_get
check set_replaces_only_its_own_line
check a_value_keeps_its_backslashes
check an_added_line_keeps_its_backslashes_and_percents
check other_lines_with_backslashes_survive_a_set_and_a_remove
check a_key_with_a_backslash_matches_only_itself
check add_works_again_when_the_file_exists
check remove_takes_out_one_setting
check get_of_a_missing_setting_is_empty_and_no_error
check show_and_path_name_the_projects_file
check a_worktree_shares_its_repos_settings
check project_flag_picks_another_project
check next_up_is_a_list_of_its_own
check settings_and_next_up_stay_apart
check next_up_may_have_the_users_own_part_below
check a_linked_settings_file_stays_a_link
check wrong_calls_print_the_usage
finish
