#!/usr/bin/env bash
# bin/move.sh, mostly through install.sh: co-herdr's files arrive in ~/.config/co-herdr from wherever they
# were, also when they are links into the user's own repos, and nothing of them is lost on the way.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# shellcheck source=tests/moving.sh
source "$(dirname "$0")/moving.sh"

a_plain_install_moves() {
  places; before "$old"
  passes "$root/install.sh" --dry-run; has "would move $old to $new"; has "would move its state/ to $state"; no_file "$new"
  passes "$root/install.sh"; has "moved    $old to $new"
  in_place; kept_all; again; no_file "$older"
  equals "$(cat "$new/backup/before-move/projects/app.md")" "$(printf '# app\n\n- Merge: me')"
}
one_from_before_the_new_name_moves() {
  places; before "$older"
  passes "$root/install.sh"; in_place; kept_all; leads_to "$older" "$new"; again
}
one_that_was_moved_to_the_new_name_moves() {
  places; before "$old"; ln -s "$old" "$older"
  passes "$root/install.sh"; in_place; kept_all; again
  [[ $older -ef $new ]] || fail "the oldest place leads elsewhere"
}
a_new_machine_starts_at_the_new_place() {
  places; passes "$root/install.sh"; in_place; no_file "$older"; again
  passes "$root/skills/coh-settings/settings.sh" --shared set Review none
  [[ -f $new/settings.md ]] || fail "the settings went elsewhere"
}

links_into_repos_arrive_as_links() {
  places; own_repos; installed "$old"; their_scripts
  passes "$root/install.sh"; in_place; links_arrived; again
  their_scripts; in_place; links_arrived; again
}
their_scripts_run_before_co_herdr_on_a_new_machine() {
  places; own_repos; their_scripts
  passes "$root/install.sh"; in_place; links_arrived; again; their_scripts; in_place; links_arrived
}
their_scripts_run_after_co_herdr_on_a_new_machine() {
  places; own_repos; passes "$root/install.sh"; their_scripts; in_place; links_arrived; again
}
# As ln does it where a folder is already, such as the empty one that an earlier installer made.
a_link_that_ended_up_inside_projects_takes_its_place() {
  places; own_repos; installed "$old"; mkdir "$old/projects"; their_scripts
  [[ -L $old/projects/projects ]] || fail "the test is wrong"
  passes "$root/install.sh"; in_place; links_arrived; again; no_file "$new/backup/from-projects"
}
but_not_over_settings_of_its_own() {
  places; own_repos; installed "$old"; mkdir "$old/projects"; echo "- Merge: you" >"$old/projects/web.md"; their_scripts
  passes "$root/install.sh"; in_place; has "has settings of its own, such as web.md"
  equals "$("$root/skills/coh-settings/settings.sh" --project web get Merge)" you
  equals "$(listing "$HOME/setup"; listing "$HOME/dots")" "$repos"
}
# It clears the old place first, which is only our link by then.
a_script_that_starts_the_old_folder_anew_makes_no_second_set() {
  places; own_repos; their_scripts; passes "$root/install.sh"
  mv "$old" "$T/gone"; their_scripts; [[ ! -L $old ]] || fail "the test is wrong"
  equals "$(setting Review) $(setting Merge)" "thorough me"
  passes "$root/install.sh"; in_place; links_arrived; again
  no_file "$new/backup/from-co-herdr"
}
the_whole_folder_as_a_link_moves_as_one() {
  places; before "$HOME/dots/all"; ln -s ../dots/all "$old"
  local was; was=$(listing "$HOME/dots")
  passes "$root/install.sh"
  leads_to "$new" "$(cd -P "$HOME/dots/all" && pwd)"; leads_to "$old" "$new"
  equals "$(listing "$HOME/dots")" "$was"; equals "$(setting Review) $(setting Merge)" "thorough me"
}
a_relative_link_still_leads_there() {
  places; own_repos; installed "$old"; ln -s ../../setup/my/co-herdr.md "$old/settings.md"
  export XDG_CONFIG_HOME="$HOME/deep/er/config"; new="$XDG_CONFIG_HOME/co-herdr"
  passes "$root/install.sh"; in_place; equals "$(setting Review)" thorough
}

both_places_are_joined_and_nothing_is_lost() {
  places; before "$old"; mkdir -p "$new/projects"; printf -- '- Review: none\n' >"$new/settings.md"
  passes "$root/install.sh"; in_place; has "both had settings.md"
  equals "$(setting Review) $(setting Merge)" "none me"
  grep -qx -- '- Review: thorough' "$new/backup/from-co-herdr/settings.md" || fail "the other one is gone"
  again
}

xdg_config_home_counts_once() {
  places; before "$old"
  export XDG_CONFIG_HOME="$HOME/conf" XDG_STATE_HOME="$HOME/st"; new="$HOME/conf/co-herdr" state="$HOME/st/co-herdr"
  passes "$root/install.sh"; in_place; kept_all
  # A program without it, such as a hook, finds the same folder, and an install there moves nothing.
  unset XDG_CONFIG_HOME XDG_STATE_HOME
  kept_all; again; no_file "$HOME/.config/co-herdr"
  another_home; export XDG_CONFIG_HOME=conf; equals "$(cd "$T" && "$root/bin/installed.sh")" "$new"
}

# As on another disk: then it's copied.
where_it_cant_be_renamed_it_is_copied() {
  places; before "$old"; mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\n[[ $1 != *.probe ]] || exit 1\nexec %s "$@"\n' "$(command -v ln)" >"$T/bin/ln"; chmod +x "$T/bin/ln"
  PATH="$T/bin:$PATH" passes "$root/install.sh"; in_place; kept_all; lacks "both had"; again
}

without_perl_it_moves_too() {
  places; before "$old"; mkdir "$T/bin"; printf '#!/bin/sh\nexit 127\n' >"$T/bin/perl"; chmod +x "$T/bin/perl"
  PATH="$T/bin:$PATH" passes "$root/install.sh"; in_place; kept_all; again
}

several_at_once_move_it_once() {
  places; before "$old"
  local i pids=()
  for i in 1 2 3 4; do "$root/bin/move.sh" >"$T/out-$i" 2>&1 & pids+=($!); done
  for i in "${pids[@]}"; do wait "$i" || fail "one failed: $(cat "$T"/out-*)"; done
  equals "$(cat "$T"/out-* | grep -c "^moved    $old to $new")" 1
  passes "$root/install.sh"; in_place; kept_all; again
}

# What an older version does at the old path all the while: a log that stays open, one made anew, and settings.
sessions_that_write_meanwhile_lose_nothing() {
  local i round open made
  for round in 1 2 3 4 5; do
    another_home; before "$old"
    ( exec >>"$old/state/open.log"; for (( i = 0; i < 300; i++ )); do echo "$i"; sleep 0.002; done ) & open=$!
    # It can find the folder gone for a moment, right before the link is there.
    ( for (( i = 0; i < 150; i++ )); do until { mkdir -p "$old/state" && echo "$i" >"$old/state/made-$i"; } 2>/dev/null; do :; done; done ) & made=$!
    for i in 1 2 3; do "$root/skills/coh-settings/settings.sh" --project "p$i" set Merge me >/dev/null || fail "settings.sh failed"; done &
    local set=$!
    passes "$root/bin/move.sh"
    wait "$open" "$made"; wait "$set" || fail "the settings weren't written"
    passes "$root/bin/move.sh"; in_place; kept_all
    equals "$(wc -l <"$state/open.log" | tr -d ' ')" 300
    for (( i = 0; i < 150; i++ )); do [[ $(cat "$state/made-$i" 2>/dev/null) == "$i" ]] || fail "round $round: made-$i is gone"; done
    for i in 1 2 3; do grep -qx -- '- Merge: me' "$new/projects/p$i.md" || fail "round $round: p$i is gone"; done
  done
}

one_that_cant_be_moved_works_where_it_is() {
  places; before "$old"; mkdir "$HOME/.config"; chmod 555 "$HOME/.config"
  if [[ -w $HOME/.config ]]; then return; fi  # root writes anywhere
  passes "$root/install.sh"; chmod 755 "$HOME/.config"
  has "so your settings stay where they are for now"; no_file "$new"; equals "$(setting Review) $(setting Merge)" "thorough me"
  passes "$root/install.sh"; in_place; kept_all
}

never_a_folder_outside_the_one_of_the_tests() {
  places; mkdir -p "$T/real" "$T/only"
  export COH_ONLY_IN="$T/only"
  exits 1 "$root/bin/installed.sh"; has "is outside $T/only"
  exits 1 "$root/install.sh"; exits 1 "$root/bin/move.sh"; no_file "$new"; no_file "$old"
  export HOME="$T/only" XDG_CONFIG_HOME="$T/real"
  exits 1 "$root/install.sh"; equals "$(ls -A "$T/real")" ""
}

it_renames_and_removes_nothing_but_its_own() {
  places; before "$old"
  local path code; code=$(sed -n '/^# ours </,/^# --- Locks/p' "$root/bin/move.sh")
  mkdir -p "$new"; echo mine >"$HOME/mine"
  # try <command>: with the functions of move.sh, and the places as they are here.
  try() { bash -c 'set -euo pipefail; source "$1/bin/installed.sh"; stay() { echo "$*" >&2; exit 1; }; there() { [[ -e $1 || -L $1 ]]; }; is_folder() { [[ -d $1 && ! -L $1 ]]; }
    eval "$2"; "${@:3}"' _ "$root" "$code" "$@"; }
  for path in "" / "$HOME" "$HOME/" "$HOME/mine" "$HOME/.claude" "$HOME/.config" "$old/../../mine" "$old/" "$old//settings.md" .claude/co-herdr "$old-mine"; do
    exits 1 try remove "$path"; exits 1 try remove_empty "$path"; exits 1 try rename "$path" "$old/new"; exits 1 try rename "$old/settings.md" "$path"
    exits 1 try swap "$path" "$old/new" "$new"; exits 1 try swap "$old/projects" "$path" "$new"
  done
  exits 1 try remove "$old/projects"; exits 1 try remove_empty "$old/projects"; exits 1 try rename "$old/settings.md" "$old/projects"
  equals "$(cat "$HOME/mine")" mine; kept_before
  ! grep -nE '(^|[^a-z_])(rm|rmdir|mv) ' "$root/bin/move.sh" | grep -vE '^[0-9]+:(#|(remove|remove_empty|rename)\(\) )' || fail "one goes round the check"
  HOME="" exits 1 "$root/bin/move.sh"; has "HOME is no full path"
}
kept_before() { [[ -f $old/settings.md && -f $old/projects/app.md && -f $old/projects/notes/app.md ]] || fail "something is gone"; }

the_panes_and_the_status_line_use_the_new_place() {
  places; before "$old"; passes "$root/install.sh"
  local limits='{"rate_limits": {"five_hour": {"used_percentage": 5, "resets_at": 9999999999}}}'
  # shellcheck disable=SC2088  # it prints a ~, for the shell Claude Code runs it in
  equals "$("$new/dashboard/status-line.sh" --settings "$T" | jq -r .statusLine.command)" "~/.config/co-herdr/dashboard/status-line.sh"
  "$old/dashboard/status-line.sh" <<<"$limits" || fail "the status line of an open session failed"
  grep -q 9999999999 "$state/limits.json" || fail "the limits went elsewhere"
  passes "$root/bin/coh" usage --once; has "5%"
}

checks a_plain_install_moves \
  one_from_before_the_new_name_moves \
  one_that_was_moved_to_the_new_name_moves \
  a_new_machine_starts_at_the_new_place \
  links_into_repos_arrive_as_links \
  their_scripts_run_before_co_herdr_on_a_new_machine \
  their_scripts_run_after_co_herdr_on_a_new_machine \
  a_link_that_ended_up_inside_projects_takes_its_place \
  but_not_over_settings_of_its_own \
  a_script_that_starts_the_old_folder_anew_makes_no_second_set \
  the_whole_folder_as_a_link_moves_as_one \
  a_relative_link_still_leads_there \
  both_places_are_joined_and_nothing_is_lost \
  xdg_config_home_counts_once \
  where_it_cant_be_renamed_it_is_copied \
  without_perl_it_moves_too \
  several_at_once_move_it_once \
  sessions_that_write_meanwhile_lose_nothing \
  one_that_cant_be_moved_works_where_it_is \
  never_a_folder_outside_the_one_of_the_tests \
  it_renames_and_removes_nothing_but_its_own \
  the_panes_and_the_status_line_use_the_new_place
finish
