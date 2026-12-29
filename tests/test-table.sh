#!/usr/bin/env bash
# `heel settings` in a terminal: the table, with the keys and clicks a user gives it. What each value means and what a
# flip writes is checked in dashboard/src/settings/tests/mod.rs, and how it looks in dashboard/src/settings/table.rs.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/screen.sh
source "$(dirname "$0")/screen.sh"

settings="$root/skills/heel-settings/settings.sh"
shared() { cat "$HOME/.config/heel/settings.md" 2>/dev/null; }
own() { cat "$HOME/.config/heel/projects/app.md" 2>/dev/null; }
some_settings() {
  "$settings" --shared set Review skim >/dev/null
  "$settings" --shared set Workers 3 >/dev/null
}
# table <step>...: as clicks, in the table.
table() { screen=settings passes clicks "$@"; }
down=$'\x1b[B' right=$'\x1b[C' left=$'\x1b[D' tab=$'\t' enter=$'\r' esc=$'\x1b'

a_flip_is_saved_at_once_and_u_takes_it_back() {
  some_settings
  # Killed right after, so nothing is left for the end.
  table shows "Settings for  app   all projects" keys "$right" shows "Saved for app. It was skim." kill
  equals "$(own | grep '^- ')" "- Review: thorough"
  table shows "this project · others: skim" keys "$right" shows "Saved for app" keys u shows "it's thorough again" kill
  equals "$(own | grep '^- ')" "- Review: thorough"
  equals "$(shared | grep '^- ')" "- Review: skim
- Workers: 3"
}

flips_in_a_row_are_one_change() {
  some_settings
  table shows Review keys "$right$right$right$right" shows "It was skim." keys u shows "it's skim again" keys q ends
  [[ $(own) != *Review* ]] || fail "$(own)"
}

# All projects got the project's value in between. Its own line has to come back all the same.
undo_goes_all_the_way_back() {
  some_settings; "$settings" set Review thorough >/dev/null
  table shows "this project" keys "$tab$right" shows "Saved for all projects" keys "$tab$left$left" shows "It was thorough" \
    keys u shows "it's thorough again" keys u shows "it's skim again" keys q ends
  equals "$(own | grep '^- ')" "- Review: thorough"
  equals "$(shared | grep '^- ')" "- Review: skim
- Workers: 3"
}

# Its line was above another one, and is there again.
undo_leaves_the_file_as_it_was() {
  local before
  "$settings" set Resume off >/dev/null; "$settings" set PRs stacked >/dev/null
  before=$(own)
  table row "Resume" keys "$right" shows "app follows all projects again" keys u shows "it's off again" keys q ends
  equals "$(own)" "$before"
}

undo_leaves_what_another_session_set() {
  some_settings
  (until [[ $(own) == *"- Review: thorough"* ]]; do sleep 0.2; done; "$settings" set Review none >/dev/null) &
  table shows Review keys "$right" shows "It was skim." shows "‹ none ›" keys u shows "Not undone: Review was changed elsewhere" keys q ends
  wait
  [[ $(own) == *"- Review: none"* ]] || fail "$(own)"
}

a_model_and_an_effort_can_be_typed() {
  some_settings
  table shows Review keys "$down$down$down$down$down$down$down$down$down" shows "The model of leads" keys "$enter" keys "opus xhigh$enter" \
    shows "Saved for app. It was default" shows "‹ xhigh ›" keys q ends
  equals "$(own | grep '^- ')" "- Lead model: opus
- Lead effort: xhigh"
}

all_projects_are_another_tab() {
  some_settings
  table shows Review keys "$tab" shows "only app" keys "$right" shows "Saved for all projects. It was skim." keys q ends
  [[ $(shared) == *"- Review: thorough"* ]] || fail "$(shared)"
  [[ $(own) != *Review* ]] || fail "$(own)"
}

the_mouse_does_the_same() {
  some_settings
  table on " all projects " shows "only app" row "PRs " on " stacked " shows "Saved for all projects" on " app " shows "tab all projects" \
    row "Permissions " on "› " shows "Saved for app" term
  [[ $(shared) == *"- PRs: stacked"* ]] || fail "$(shared)"
  equals "$(own | grep -c '^- ')" 1
}

another_model_can_be_typed() {
  some_settings
  table shows Review keys "$down$down$down$down$down$down$down$down$down" shows "The model of leads" keys "$enter" shows "Type a model" \
    keys "claude-opus-5x" keys $'\x7f' keys "$enter" shows "Saved for app" keys "$enter" keys nothing keys "$esc" shows "enter type a model" term
  [[ $(own) == *"- Lead model: claude-opus-5"* ]] || fail "$(own)"
  [[ $(own) != *nothing* ]] || fail "$(own)"
}

what_cant_be_is_refused_and_said() {
  some_settings
  table shows Review keys "$down$down$down$down" shows "How many leads" keys "$enter" keys "0$enter" shows "Not saved: Busy at once can be" keys q ends
  [[ $(own) != *Workers* ]] || fail "$(own)"
}

the_defaults_say_what_they_are_now() {
  table shows "default (opus)" shows "default (xhigh)" term
}

# heel init runs it before it starts anything. Its exit status says whether to go on.
the_first_look_goes_on_with_enter_and_not_with_q() {
  local screen="settings --start"
  mkdir -p "$T/desk"; cd "$T/desk" || exit 1  # no repository, no settings, and not in herdr
  export HERDR_ENV=""
  passes clicks shows "Settings for  desk   all projects" shows "This is how it will work here" shows "enter start" keys "$enter" ends; has "ended 0"
  passes clicks shows "q start nothing" keys q ends; has "ended 3"
  passes clicks shows "q start nothing" int; has "ended 3"
  passes clicks shows "q start nothing" term; has "ended 3"
  [[ ! -e $HOME/.config/heel ]] || fail "it wrote something: $(find "$HOME/.config/heel")"
  # Only what was changed is written, and before it goes on.
  passes clicks shows Merge keys "$down$right$enter" ends; has "ended 0"
  equals "$(grep '^- ' "$HOME/.config/heel/projects/desk.md")" "- Merge: me"
  [[ -z $(shared) ]] || fail "$(shared)"
}

# The last flip is written, however it ends, and the terminal is as before.
it_ends_without_losing_a_flip() {
  local end
  for end in "keys q ends" int term; do
    [[ ! -e $HOME/.config/heel ]] || mv "$HOME/.config/heel" "$T/before-${end// /-}"; some_settings
    # shellcheck disable=SC2086  # the words of a step
    table shows Review keys "$right" $end
    [[ $(own) == *"- Review: thorough"* ]] || fail "after $end: $(own)"
    has "ended 0"; lacks "not as before"
  done
}

what_someone_else_changes_shows() {
  some_settings
  (sleep 3; "$settings" set PRs stacked >/dev/null) &
  table shows "‹ single ›" shows "‹ stacked ›" term
  wait
}

outside_a_project_there_is_one_tab() {
  some_settings
  mkdir -p "$T/desk"; cd "$T/desk" || exit 1
  table shows "Settings for  all projects" keys "$tab$right" shows "Saved for all projects" term
  [[ $(shared) == *"- Review: thorough"* ]] || fail "$(shared)"
  [[ ! -e $HOME/.config/heel/projects ]] || fail "it made a project of it"
}

settings_that_cant_be_read_are_said() {
  some_settings
  chmod 000 "$HOME/.config/heel/settings.md"
  exits 1 "$pane" settings
  has "heel: the settings can't be read"; has "settings.md"
}

check a_flip_is_saved_at_once_and_u_takes_it_back
check flips_in_a_row_are_one_change
check undo_goes_all_the_way_back
check undo_leaves_the_file_as_it_was
check undo_leaves_what_another_session_set
check a_model_and_an_effort_can_be_typed
check all_projects_are_another_tab
check the_mouse_does_the_same
check another_model_can_be_typed
check what_cant_be_is_refused_and_said
check the_defaults_say_what_they_are_now
check the_first_look_goes_on_with_enter_and_not_with_q
check it_ends_without_losing_a_flip
check what_someone_else_changes_shows
check outside_a_project_there_is_one_tab
check settings_that_cant_be_read_are_said
finish
