#!/usr/bin/env bash
# bin/coordinator: its flags and the name init picks. What init opens in herdr
# isn't checked here.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

coordinator="$root/bin/coordinator"
role() { mkdir -p "$HOME/.claude/herdr-coord"; echo role >"$HOME/.claude/herdr-coord/coordinator.md"; }
setting() { "$root/skills/coord-settings/settings.sh" --project app get "$1"; }
nothing_opened() { not_called " create "; not_called "agent start"; }

# refuses <flag> <value>: exits 1 and names the flag.
refuses() {
  exits 1 "$coordinator" web "$repo" "$1" "$2"
  has "coordinator: $1 is"
}

wrong_flag_values_are_refused_by_name() {
  role
  refuses --review deep
  refuses --merge them
  refuses --prs many
  refuses --permissions bypassPermissions
  refuses --workers 0
  refuses --workers -1
  refuses --workers two
  refuses --worker-model "sonnet for now"
  nothing_opened
}

wrong_calls_print_the_usage() {
  role
  local flag
  exits 2 "$coordinator"
  has "usage: coordinator"
  exits 2 "$coordinator" web "$repo" extra
  exits 2 "$coordinator" web --nonsense
  exits 2 "$coordinator" init "$repo" extra
  for flag in --review --merge --prs --permissions --workers --worker-model; do exits 2 "$coordinator" web "$repo" "$flag"; done
  nothing_opened
}

general_goes_only_with_init() {
  role
  exits 1 "$coordinator" web "$repo" --general
  has "--general goes with init"
  nothing_opened
}

wrong_names_and_places_are_refused() {
  role
  exits 1 "$coordinator" Web "$repo"
  has "name must match"
  exits 1 "$coordinator" abcdefghijklmnopqrstuvwxyz0 "$repo"
  has "too long for a herdr name"
  exits 1 "$coordinator" web "$T/nowhere"
  has "is not a directory"
  exits 1 "$coordinator" web "$HOME"
  has "is not a git repository"
  HERDR_ENV="" exits 1 "$coordinator" web "$repo"
  has "from inside a herdr pane"
  nothing_opened
}

a_missing_role_is_refused() {
  exits 1 "$coordinator" web "$repo"
  has "missing $HOME/.claude/herdr-coord/coordinator.md"
  nothing_opened
}

starts_without_flags_or_settings() {
  role
  passes "$coordinator" web "$repo"
  has "coordinator web "
  has "permissions auto"
  [[ ! -e $HOME/.claude/herdr-coord/projects/app.md ]] || fail "it wrote settings nobody asked for"
}

every_flag_is_written_to_the_settings() {
  role
  passes "$coordinator" web "$repo" --review none --merge me --prs stacked --permissions manual --workers 3 --worker-model auto
  has "permissions manual"
  equals "$(setting Review) $(setting Merge) $(setting PRs) $(setting Permissions) $(setting Workers) $(setting "Worker model")" "none me stacked manual 3 auto"
}

# Only one flag given: the lines for the others must not end the script.
one_flag_alone_is_enough() {
  role
  passes "$coordinator" web "$repo" --review thorough
  has "coordinator web "
  equals "$(setting Review)" thorough
  equals "$(setting Workers)" ""
}

no_repo_runs_in_a_plain_folder() {
  role
  mkdir "$T/desk"
  passes "$coordinator" --no-repo desk "$T/desk"
  has "$T/desk, in place"
}

# init_name <folder> <name>
init_name() {
  mkdir -p "$T/folders/$1"
  passes "$coordinator" init "$T/folders/$1" --no-general
  has "coordinator $2 "
}

init_turns_the_folder_name_into_a_herdr_name() {
  role
  init_name plain plain
  init_name My.Big_Project my-big_project
  init_name 'two words' two-words
  init_name 2nd-site nd-site
  init_name _.notes notes
}

init_cuts_a_long_folder_name() {
  role
  init_name abcdefghijklmnopqrstuvwxyz-and-more abcdefghijklmnopqrstuvwx
  # With the general session too: the fake herdr refuses a name over 32 characters.
  passes "$coordinator" init "$T/folders/abcdefghijklmnopqrstuvwxyz-and-more"
}

init_refuses_a_folder_name_without_letters() {
  role
  mkdir "$T/2026"
  exits 1 "$coordinator" init "$T/2026" --no-general
  has "name must match"
  nothing_opened
}

init_in_a_worktree_takes_the_repos_name() {
  role
  worktree feat/x
  passes "$coordinator" init "$path" --no-general
  has "coordinator app "
}

check wrong_flag_values_are_refused_by_name
check wrong_calls_print_the_usage
check general_goes_only_with_init
check wrong_names_and_places_are_refused
check a_missing_role_is_refused
check starts_without_flags_or_settings
check every_flag_is_written_to_the_settings
check one_flag_alone_is_enough
check no_repo_runs_in_a_plain_folder
check init_turns_the_folder_name_into_a_herdr_name
check init_cuts_a_long_folder_name
check init_refuses_a_folder_name_without_letters
check init_in_a_worktree_takes_the_repos_name
finish
