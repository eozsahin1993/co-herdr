#!/usr/bin/env bash
# skills/heel-settings/settings.sh, as other scripts and people call it: the call itself, what the real scripts and a repo have
# to do with it, links, the lock, and files that can't be read or written. All else about settings is checked in Rust, side by
# side in one process: dashboard/src/settings/tests/mod.rs.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

settings="$root/skills/heel-settings/settings.sh"
data() { echo "$HOME/.config/heel"; }
file() { echo "$(data)/projects/app.md"; }
notes() { echo "$(data)/projects/notes/app.md"; }
shared() { echo "$(data)/settings.md"; }
# lines [<file>]: its settings and rules, without the words around them.
lines() { grep '^- ' "${1:-$(file)}"; }
# is <Key> <value>: what is in force.
is() { passes "$settings" get "$1"; equals "$out" "$2"; }
# old_file: a project's file from before, with a bit of everything.
old_file() {
  mkdir -p "$(data)/projects"
  cat >"$(file)" <<'EOF'
# app

What the coordinator follows in this project. Tell it to change something, or edit this file.

- Review: skim
- Setup: npm ci && printf '%s\n' "\t"
- Merge: me
- Two at a time at most
  when CI is slow

## Mine

Some words of my own.

- PRs: stacked
- Compact at: 200k
  as the chats are long here

## Next up

- Merge: should leads do it?
- After merge: in a terminal, run it (#4)
  and then once more

## Below

- the last rule
EOF
}

set_then_get() {
  passes "$settings" set Review thorough
  passes "$settings" get Review
  equals "$out" thorough
}

# On its way through the script, no \n may become a line break and no \t a tab.
a_value_keeps_its_backslashes() {
  local value='grep "\bfoo\n\t\\" C:\new\table & done'
  passes "$settings" set Setup "$value"
  passes "$settings" get Setup
  equals "$out" "$value"
  passes "$settings" set Setup "$value again"
  passes "$settings" get Setup
  equals "$out" "$value again"
  equals "$(lines "$(notes)" | wc -l | tr -d ' ')" 1
}

what_claude_would_not_do_as_asked_is_said() {
  passes "$settings" set 'Lead model' 'claude-haiku-4-5 high'
  has "claude-haiku-4-5 has no effort levels, so the effort high does nothing"
  passes "$settings" set 'Lead effort' low; has "claude-haiku-4-5 has no effort levels"
  passes "$settings" set 'Lead model' opsu
  has "doesn't know the model opsu"
  FAKE_EFFORT=low passes "$settings" set 'Lead model' 'opus xhigh'
  has "would run at the effort low, not xhigh"; has "CLAUDE_CODE_EFFORT_LEVEL"
  passes "$settings" set 'Lead model' 'opus xhigh'
  lacks "Claude Code"; has "leads started from now on"
  passes "$settings" --shared set 'Coordinator effort' max
  has "once the coordinator is restarted"; has "heel resume"
  passes "$settings" --shared remove 'Coordinator effort'; has "heel resume"
  lacks "keeps the one"
  passes "$settings" --shared set 'Coordinator model' opus; lacks "keeps the one"
  passes "$settings" --shared remove 'Coordinator model'; has "keeps the one its conversation had"
  passes "$settings" check 'Lead model' 'opus max'; equals "$out" ""
  exits 1 "$settings" check 'Lead model' 'opus hihg'
  is 'Lead effort' xhigh
}

# machine <name>: from here on, on that one. Both have the same files, by links, as with dotfiles.
machine() {
  export HOME="$T/$1"
  [[ -d $HOME ]] || { mkdir -p "$HOME/.config/heel" "$T/dotfiles/projects"; ln -s "$T/dotfiles/settings.md" "$(shared)"; ln -s "$T/dotfiles/projects" "$(data)/projects"; }
}
machines_that_share_the_files_agree() {
  machine a
  passes "$settings" carry
  passes "$settings" --shared set 'Worker model' haiku; passes "$settings" set 'Worker model' sonnet
  machine b
  passes "$settings" carry; equals "$out" ""
  is 'Lead model' ""; is 'Worker model' sonnet
  passes "$settings" --shared set 'Lead model' opus
  machine a
  is 'Lead model' opus
  passes "$settings" --shared remove 'Lead model'
  machine c
  passes "$settings" carry; equals "$out" ""
  is 'Lead model' ""
  [[ -L $(shared) && -L $(data)/projects ]] || fail "a link is gone"
}

path_and_files_say_where() {
  passes "$settings" path
  equals "$out" "$(file)"
  passes "$settings" files
  equals "$out" "$(shared)
$(file)"
}

# --- An older file, links, the lock, and files that can't be written ---

# As when it was killed after it wrote the notes: the old file is still there, whole.
one_that_was_cut_short_is_finished_without_doubles() {
  old_file; cp "$(file)" "$T/old"
  passes "$settings" tidy; cp "$(notes)" "$T/notes"
  cp "$T/old" "$(file)"
  ln -s 999999 "$(data)/state/settings.lock"  # and its lock was left
  passes "$settings" tidy
  equals "$(cat "$(notes)")" "$(cat "$T/notes")"
  equals "$(ls "$(data)/backup/projects")" app.md
  [[ ! -L $(data)/state/settings.lock ]] || fail "the lock is still there"
}

# One that writes the whole old file again while it's being tidied up, over and over.
nothing_is_lost_while_an_older_coordinator_writes() {
  old_file
  local i pid
  (for i in $(seq 1 40); do printf -- '- idea %s\n' "$i" >>"$(file)"; done) & pid=$!
  for i in 1 2 3 4 5 6; do run "$settings" tidy; [[ $status -eq 0 ]] || fail "$out"; done
  wait "$pid"
  passes "$settings" tidy
  for i in $(seq 1 40); do
    grep -qxF -- "- idea $i" "$(notes)" || fail "idea $i is gone"
  done
}

several_at_once_lose_nothing() {
  old_file
  local i pids=()
  for i in 1 2 3 4 5 6 7 8; do "$settings" next add "idea $i" >/dev/null & pids+=($!); done
  "$settings" set Workers 7 >/dev/null & pids+=($!)
  for i in "${pids[@]}"; do wait "$i" || fail "one failed"; done
  passes "$settings" next
  equals "$(wc -l <<<"$out" | tr -d ' ')" 10
  is Workers 7; is Review skim
  equals "$(grep -c 'npm ci' "$(notes)")" 1
}

linked_files_stay_links() {
  old_file
  mkdir -p "$T/dotfiles"
  mv "$(file)" "$T/dotfiles/app.md"; ln -s ../../../../dotfiles/app.md "$(file)"
  : >"$T/dotfiles/settings.md"; ln -s "$T/dotfiles/settings.md" "$(shared)"
  chmod 600 "$T/dotfiles/settings.md"
  passes "$settings" --shared set Review skim
  passes "$settings" --shared add 'English only'
  passes "$settings" tidy
  [[ -L $(file) && -L $(shared) && ! -L $T/dotfiles/app.md ]] || fail "a link is gone"
  equals "$(lines "$T/dotfiles/settings.md")" "- Review: skim
- English only"
  equals "$(lines "$T/dotfiles/app.md")" "- Merge: me
- PRs: stacked
- Compact at: 200k"
  equals "$(find "$T/dotfiles/settings.md" -perm 600)" "$T/dotfiles/settings.md"
  [[ ! -L $(data)/backup/projects/app.md ]] || fail "the copy is a link"
  equals "$(ls "$T/dotfiles")" "app.md
settings.md"
}

a_linked_folder_stays_a_link() {
  old_file
  mv "$(data)/projects" "$T/dotfiles"; ln -s "$T/dotfiles" "$(data)/projects"
  passes "$settings" tidy; passes "$settings" set Workers 2
  [[ -L $(data)/projects ]] || fail "the link is gone"
  grep -q 'npm ci' "$T/dotfiles/notes/app.md" || fail "the notes aren't beside it"
  # Or all of it.
  mv "$(data)" "$T/all"; ln -s "$T/all" "$(data)"
  passes "$settings" --shared set PRs stacked
  [[ -L $(data) && -e $T/all/settings.md ]] || fail "the link is gone"
}

a_link_to_a_file_that_isnt_there_yet_makes_it() {
  mkdir -p "$(data)"; ln -s "$T/dotfiles/settings.md" "$(shared)"
  passes "$settings" --shared set Review none
  [[ -L $(shared) && -f $T/dotfiles/settings.md ]] || fail "no file, or no link"
  is Review none
}

a_file_that_is_read_only_can_still_be_read() {
  [[ $(id -u) != 0 ]] || return 0
  old_file; mkdir "$T/dotfiles"
  mv "$(file)" "$T/dotfiles/app.md"; ln -s "$T/dotfiles/app.md" "$(file)"; chmod 500 "$T/dotfiles"
  local i
  for i in 1 2; do
    passes "$settings" show
    has "couldn't be tidied up"; has "- the last rule"; has "- Compact at: 200k"
    equals "$(grep -c 'npm ci' <<<"$out")" 1
    out=$("$settings" next 2>/dev/null)
    equals "$out" "1. Merge: should leads do it?
2. After merge: in a terminal, run it (#4)"
  done
  # Its rules stay there alone, so a change of them counts at once.
  [[ ! -e $(notes) ]] || fail "it wrote notes"
  chmod 700 "$T/dotfiles"; sed 's/npm ci/make setup/; s/the last rule/another rule/' "$T/dotfiles/app.md" >"$T/new"; cat "$T/new" >"$T/dotfiles/app.md"; chmod 500 "$T/dotfiles"
  passes "$settings" show
  has "make setup"; lacks "npm ci"; has "another rule"; lacks "the last rule"
  # And nothing at all can be written.
  chmod 500 "$(data)" "$(data)/projects" "$(data)/state"
  passes "$settings" show
  chmod 700 "$(data)" "$(data)/projects" "$(data)/state" "$T/dotfiles"
  has "- another rule"; has "1. Merge: should"; has "| Merge | me |"
}

one_that_cant_be_written_stays_and_still_counts() {
  [[ $(id -u) != 0 ]] || return 0
  old_file; cp "$(file)" "$T/old"
  mkdir -p "$(data)/state"; chmod 500 "$(data)" "$(data)/projects"
  run "$settings" tidy
  chmod 700 "$(data)" "$(data)/projects"
  [[ $status -ne 0 ]] || fail "it says it worked"
  cmp -s "$T/old" "$(file)" || fail "it changed"
  is Review skim; is Merge me
}

a_worktree_shares_its_repos_settings() {
  passes "$settings" set Merge me
  worktree feat/x
  cd "$path" || exit 1
  passes "$settings" get Merge
  equals "$out" me
}

# A worktree would get the settings of a project named after its folder, and so none.
# shellcheck disable=SC2016  # for the git that it makes
a_git_that_was_stopped_is_no_answer() {
  passes "$settings" set Merge me; worktree feat/x; cd "$path" || exit 1
  mkdir "$T/bin"
  printf '#!/bin/bash\n[[ $1 != rev-parse ]] || kill -9 $$\nexec "%s" "$@"\n' "$(command -v git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  PATH="$T/bin:$PATH" exits 1 "$settings" get Merge
  equals "$out" "settings.sh: git was stopped before it said which project this is, so nothing was done"
}

project_flag_picks_another_project() {
  passes "$settings" --project other set Merge me
  [[ ! -e $(file) ]] || fail "it wrote app's settings"
  passes "$settings" --project other get Merge
  equals "$out" me
}

wrong_calls_print_the_usage() {
  exits 2 "$settings"
  exits 2 "$settings" get
  exits 2 "$settings" set Review
  exits 2 "$settings" set 'Bad:Key' x
  exits 2 "$settings" remove
  exits 2 "$settings" --shared next
  exits 2 "$settings" --shared show
  exits 2 "$settings" --nonsense
  has "settings.sh remove <Key>"
  has "settings.sh next remove <n>"
  exits 2 "$settings" next add
  exits 2 "$settings" next remove x
  exits 1 "$settings" next remove 1
}

# fits: no line of the output is over 80 characters.
fits() {
  python3 -I -c 'import sys; sys.exit(any(len(l.rstrip("\n")) > 80 for l in open(sys.argv[1], encoding="utf-8")))' <(printf '%s\n' "$out") \
    || fail "over 80 columns: $out"
}
heel() { passes "$root/bin/heel" settings; fits; }

heel_settings_shows_a_project_with_its_own() {
  passes "$settings" --shared set Review skim
  passes "$settings" --shared set Workers 3
  passes "$settings" --shared set 'Coordinator model' 'opus xhigh'
  passes "$settings" --shared set 'Worker effort' high
  passes "$settings" --shared add 'Pull requests in English, · with enough words in the rule to need a second line of it'
  passes "$settings" set Review thorough
  passes "$settings" set Merge me
  passes "$settings" set 'Worker model' a-model-with-a-name-that-is-longer-than-the-column-is-wide
  passes "$settings" add 'Setup: npm ci'
  mkdir -p sub; cd sub || exit 1
  HERDR_ENV="" heel
  has "Settings of app"$'\n\n'"Setting            Value                                    From"$'\n'
  has "Review             thorough: a full code review             this project"$'\n'"$(printf '%60s' '')(others: skim)"
  has "Merge              the coordinator: it merges by itself     this project"
  has "Busy at once       3: leads and workers together            all projects"
  has "PRs                single: one per task                     default"
  has "Coordinator model  opus, effort xhigh                       all projects"
  has "Lead model         not set: Claude Code's own default       default"
  has "Compact at         not set: your own /autocompact decides   default"
  has $'Rules for all projects\n\n- Pull requests'; has $'\n  '; has $'Rules for this project\n\n- Setup: npm ci'
  lacks "|"; lacks "**"; lacks "# "
  equals "$(tail -1 <<<"$out")" "To change them: heel settings in a terminal, or say in Claude what to change."
}

heel_settings_shows_a_project_without_its_own() {
  heel
  has "Settings of app"; has "Merge              you: you merge "; lacks "this project"; lacks "Rules"
  [[ ! -e $(data) ]] || fail "looking made files"
}

heel_settings_outside_a_project_shows_those_for_all() {
  passes "$settings" --shared set Review thorough
  passes "$settings" --shared add 'English only'
  mkdir -p "$T/desk"; cd "$T/desk" || exit 1
  heel
  has "Settings of all your projects"; has "Merge              set in each project"; has "thorough: a full code review"; has "- English only"
  passes "$settings" set Merge me  # now it is one, without a repository
  heel
  has "Settings of desk"; has "the coordinator: it merges by itself"
}

# Such as the real ones, reached with another HOME or through a link.
settings_outside_the_tests_are_refused() {
  local real="$T/real" call
  mkdir -p "$real/.config/heel" "$T/try/.config"
  ln -s "$real/.config/heel" "$T/try/.config/heel"
  export HEEL_ONLY_IN="$T/try"
  for HOME in "$real" "$T/try"; do
    export XDG_CONFIG_HOME="$HOME/.config"
    for call in "--shared set Review none" "set Merge me" "show" "show --terminal"; do
      # shellcheck disable=SC2086  # the words of a call
      exits 1 "$settings" $call
      has "is outside $T/try"
    done
  done
  equals "$(ls -A "$real/.config/heel")" ""
  # The folder itself may be reached through a link, as /tmp is on macOS.
  ln -s "$T/linked" "$T/link"; mkdir -p "$T/linked/.config/heel"
  HOME="$T/link" XDG_CONFIG_HOME="$T/link/.config" HEEL_ONLY_IN="$T/link" passes "$settings" --shared set Review none
}

# --- What the table asks ---

# Nothing at all with exit 0 would be taken for "not set". A file that may not grow is as good as a full disk.
an_answer_that_cannot_be_written_is_no_answer() {
  local program; passes "$settings" set Review thorough
  program=$(bash -c 'source "$1/dashboard/settings-program.sh"; settings_ready; echo "$settings_program"' _ "$root")
  small() ( trap '' XFSZ; ulimit -f 0; "$program" settings.sh "$(data)" --project app "$@" >"$T/said" )
  exits 1 small get Review; has "settings.sh: not all that it has to say could be written"; equals "$(cat "$T/said")" ""
  # Who stops reading has what they wanted.
  { "$settings" show; echo $? >"$T/status"; } | true; equals "$(cat "$T/status")" 0
}

# In the words of settings.sh, whatever the commands it runs say before that.
what_cant_be_written_is_said() {
  passes "$settings" set Review skim
  chmod 500 "$(data)/projects"
  exits 1 "$settings" pick Review none
  [[ $(tail -1 <<<"$out") == "settings.sh: couldn't write beside $(file), so it stays as it is" ]] || fail "$out"
  chmod 700 "$(data)/projects"
  export HOME="$T/closed" XDG_CONFIG_HOME="$T/closed/.config"; mkdir -p "$HOME/.config/heel"; chmod 500 "$HOME/.config/heel"
  exits 1 "$settings" pick Review none
  equals "$out" "settings.sh: can't write in $HOME/.config/heel, so nothing was changed"
  chmod 700 "$HOME/.config/heel"
}

# A folder without a repository is a project once it has settings, or if it's said.
here_is_a_project_without_a_repository_too() {
  mkdir -p "$T/desk"; cd "$T/desk" || exit 1
  passes "$settings" table; lacks $'project\t'
  passes "$settings" --here table; has $'project\tdesk'
  [[ ! -e $(data) ]] || fail "looking made files"
  passes "$settings" --here pick Merge 'the coordinator'
  passes "$settings" table; has $'project\tdesk'; equals "$(field Merge 5)" me
}

# There the item was in projects/notes/.md, and nobody saw it again.
in_no_project_next_up_is_refused() {
  mkdir "$T/gone"; cd "$T/gone" || exit 1; rmdir "$T/gone"
  exits 1 "$settings" next add "an idea"; has "no project was found, as this folder is gone"; has "So nothing was changed"
  passes "$settings" --project app next add "an idea"
  cd / || exit 1
  exits 1 "$settings" next add "another"; has "settings.sh --project <name>"
  exits 1 "$settings" next; has 'So its "Next up" isn'"'"'t known'; lacks "nothing next up"
  passes "$settings" get Review; has "settings.sh: no project was found"; equals "$("$settings" get Review 2>/dev/null)" skim
  [[ ! -e $(data)/projects/notes/.md && ! -e $(data)/projects/.md ]] || fail "it's in a file without a name"
}

# field <Key> <n>: that field of its line in the table.
field() { awk -F'\t' -v key="$1" -v n="$2" '$1 == "setting" && $2 == key {print $n}' <<<"$out"; }

the_table_outside_a_project_is_for_all_of_them() {
  passes "$settings" --shared set Review none
  mkdir -p "$T/desk"; cd "$T/desk" || exit 1
  passes "$settings" table
  lacks $'project\t'; equals "$(field Review 5)|$(field Review 6)" "|none"
  [[ ! -e $(data)/projects ]] || fail "it made a project of it"
}

# shellcheck disable=SC2016  # the ` are Claude Code's
now_says_what_the_default_is() {
  passes "$settings" now Lead; equals "$out" $'opus\txhigh'
  passes "$settings" now Lead sonnet; equals "$out" $'sonnet\tmedium'
  # With no model set, it says so inside the name.
  echo 'Current model: `Opus 5.6 (default)`' >"$FAKE/runs-as"
  passes "$settings" now Lead; equals "$out" $'opus\tmedium'
  echo 'Current model: `Opus 4.8 (default)` (effort: low)' >"$FAKE/runs-as"
  passes "$settings" now Lead; equals "$out" $'Opus 4.8\tlow'
  # A version without the short name that is this one: the whole name.
  echo 'Current model: `Opus 4.8` (effort: high)' >"$FAKE/runs-as"
  passes "$settings" now Coordinator; equals "$out" $'Opus 4.8\thigh'
  # What it doesn't say isn't made up.
  echo 'Something else.' >"$FAKE/runs-as"
  passes "$settings" now Worker; [[ $out == $'\t'* ]] || fail "$out"
  exits 2 "$settings" now Review
  exits 2 "$settings" now
}

check settings_outside_the_tests_are_refused
check heel_settings_shows_a_project_with_its_own
check heel_settings_shows_a_project_without_its_own
check heel_settings_outside_a_project_shows_those_for_all
check set_then_get
check a_value_keeps_its_backslashes
check what_claude_would_not_do_as_asked_is_said
check machines_that_share_the_files_agree
check path_and_files_say_where
check one_that_was_cut_short_is_finished_without_doubles
check nothing_is_lost_while_an_older_coordinator_writes
check several_at_once_lose_nothing
check linked_files_stay_links
check a_linked_folder_stays_a_link
check a_link_to_a_file_that_isnt_there_yet_makes_it
check a_file_that_is_read_only_can_still_be_read
check one_that_cant_be_written_stays_and_still_counts
check a_worktree_shares_its_repos_settings
check a_git_that_was_stopped_is_no_answer
check project_flag_picks_another_project
check wrong_calls_print_the_usage
check an_answer_that_cannot_be_written_is_no_answer
check what_cant_be_written_is_said
check here_is_a_project_without_a_repository_too
check in_no_project_next_up_is_refused
check the_table_outside_a_project_is_for_all_of_them
check now_says_what_the_default_is
finish
