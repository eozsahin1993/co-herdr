#!/usr/bin/env bash
# What the table of `coh settings` asks of skills/coh-settings/settings.sh: all there is to show, and to save a flip.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

settings="$root/skills/coh-settings/settings.sh"
data() { echo "$HOME/.claude/co-herdr"; }
file() { echo "$(data)/projects/app.md"; }
notes() { echo "$(data)/projects/notes/app.md"; }
shared() { echo "$(data)/settings.md"; }
# lines [<file>]: its settings and rules, without the words around them.
lines() { grep '^- ' "${1:-$(file)}"; }
# is <Key> <value>: what is in force.
is() { passes "$settings" get "$1"; equals "$out" "$2"; }

# The user knows two things by another name than the files have.
the_users_names_work_as_well_as_the_files() {
  passes "$settings" set 'Busy at once' 3; is Workers 3; is 'Busy at once' 3
  passes "$settings" set Merge 'the coordinator'; is Merge me
  equals "$(lines)" "- Workers: 3
- Merge: me"
  passes "$settings" set 'busy at once' 'no limit'; is Workers none
  passes "$settings" set Merge you; passes "$settings" set Merge coordinator; is Merge me
  passes "$settings" add 'Busy at once: 5'; is Workers 5
  passes "$settings" --shared set 'Busy at once' 2
  passes "$settings" show --chat
  has "| Busy at once | 5: leads and workers together | **this project** (others: 2) |"
  has "| Merge | the coordinator: it merges by itself | **this project** |"; lacks Workers
  exits 1 "$settings" set 'Busy at once' 0; has "Busy at once can be no limit or a number, 1 or more, not: 0"
  exits 1 "$settings" set Merge them; has "Merge can be you or the coordinator, not: them"
  passes "$settings" remove 'Busy at once'; is Workers 2
}

# pinned: the lines that the project has, but for the empty one that says that its Worker model is for workers alone.
pinned() { lines | grep -v '^- Lead model:$' || true; }

a_flip_keeps_only_what_differs() {
  passes "$settings" --shared set Review thorough
  passes "$settings" pick Review skim; equals "$out" ""; equals "$(pinned)" "- Review: skim"
  passes "$settings" pick Review thorough; equals "$out" ""; equals "$(pinned)" ""
  # So it follows the others again, and the default too.
  passes "$settings" --shared set Review none; is Review none
  passes "$settings" pick PRs stacked; passes "$settings" pick PRs single; equals "$(pinned)" ""
  passes "$settings" pick 'Worker model' opus; passes "$settings" pick 'Worker model' default; equals "$(pinned)" ""
  passes "$settings" --shared set 'Worker model' sonnet
  passes "$settings" pick 'Worker model' default; equals "$(pinned)" "- Worker model: default"
  passes "$settings" pick 'Compact at' 200k; passes "$settings" pick 'Compact at' default; equals "$(pinned)" "- Worker model: default"
  # Who merges is decided, not followed.
  passes "$settings" pick Merge 'the coordinator'; passes "$settings" pick Merge you
  has ""; equals "$(pinned | tail -1)" "- Merge: you"
}

a_flip_for_all_projects_keeps_what_the_coordinator_asks_for() {
  passes "$settings" --shared pick Review skim; passes "$settings" --shared pick 'Busy at once' 'no limit'; passes "$settings" --shared pick PRs single
  equals "$(lines "$(shared)")" "- Review: skim
- Workers: none
- PRs: single"
  passes "$settings" show; lacks "--shared set"
  passes "$settings" --shared pick Animations off; passes "$settings" --shared pick Animations on
  [[ $(lines "$(shared)") != *Animations* ]] || fail "it kept the default"
  exits 1 "$settings" --shared pick Merge you; has "in each project"
}

a_flip_says_only_what_there_is_to_know() {
  passes "$settings" pick 'Lead model' opsu
  has "doesn't know the model opsu"; is 'Lead model' opsu
  exits 1 "$settings" pick Review deep; has "Review can be none, skim, thorough, not: deep"
  exits 1 "$settings" pick 'Compact at' 50k; has "Compact at can be 100k tokens or more, not: 50k"
  exits 2 "$settings" pick Setup 'npm ci'
  exits 2 "$settings" pick Review
}

# More that its line says, such as an exception, isn't lost to a flip.
a_flip_leaves_the_words_after_a_value() {
  mkdir -p "$(data)/projects"
  printf -- '# app\n\n- PRs: stacked\n  but single for docs\n' >"$(file)"
  passes "$settings" table; equals "$(field PRs 8)" "asked own-more"
  passes "$settings" pick PRs single
  is PRs single; grep -q 'but single for docs' "$(file)" || fail "$(cat "$(file)")"
}

# As a change of it for all projects may have come in between.
to_undo_a_flip_writes_back_what_was_there() {
  passes "$settings" set Review skim
  passes "$settings" --shared set Review skim
  passes "$settings" pick Review none; passes "$settings" back Review none skim ""
  equals "$out" ""; equals "$(pinned)" "- Review: skim"
  # Also what it can't have, and for a role.
  by_hand Review deep
  passes "$settings" pick Review none; passes "$settings" back Review none deep ""; is Review deep
  passes "$settings" --shared set 'Lead model' opus; passes "$settings" back 'Lead model' "" opus ""
  [[ $(lines) == *"- Lead model: opus"* ]] || fail "$(lines)"
  passes "$settings" --shared back 'Compact at' "" 50k ""; [[ $(lines "$(shared)") == *"- Compact at: 50k"* ]] || fail "$(lines "$(shared)")"
}

# Taken out by a flip, it isn't at the end of the file then, below the rules.
to_undo_a_flip_puts_a_line_back_in_its_place() {
  local before
  mkdir -p "$(data)"
  printf -- '# All projects\n\n- Lead model: opus\n- Lead effort: high\n- PRs: stacked\n  but single for docs\n- Animations: off\n- A rule \\n of mine\n\n## Mine\n\nSome words.\n' >"$(shared)"
  before=$(cat "$(shared)")
  passes "$settings" --shared pick Animations on; [[ $(cat "$(shared)") != *Animations* ]] || fail "it's still there"
  passes "$settings" --shared pick 'Lead model' 'default default'; [[ $(lines "$(shared)") != *Lead* ]] || fail "$(cat "$(shared)")"
  passes "$settings" --shared back 'Lead effort' "" high '- PRs:' 'Lead model' "" opus '- Lead effort:'
  passes "$settings" --shared back Animations "" off '- A rule \n of mine'
  equals "$(cat "$(shared)")" "$before"
  # Round and back to what it was, it has the same place.
  passes "$settings" --shared pick Animations on; passes "$settings" --shared pick Animations off '- A rule \n of mine'
  equals "$(cat "$(shared)")" "$before"
  # That item is gone meanwhile: to the end of the list.
  passes "$settings" --shared pick Animations on; passes "$settings" --shared back Animations "" off '- Gone:'
  equals "$(lines "$(shared)" | tail -1)" "- Animations: off"
}

to_undo_a_flip_leaves_what_someone_else_changed_since() {
  passes "$settings" set Review thorough
  passes "$settings" pick Review none
  passes "$settings" set Review skim  # another session
  passes "$settings" back Review none thorough ""
  equals "$out" "Review was changed elsewhere meanwhile, so it stays as it is now"; is Review skim
  # It has been undone by someone else already.
  passes "$settings" back Review none skim ""; equals "$out" ""; is Review skim
  # Of a model and its effort, both stay.
  passes "$settings" pick 'Lead model' 'opus xhigh'; passes "$settings" set 'Lead effort' low
  passes "$settings" back 'Lead effort' xhigh "" "" 'Lead model' opus "" ""
  has "Lead effort was changed elsewhere"; is 'Lead model' opus; is 'Lead effort' low
  # An exception that someone wrote below it isn't lost either.
  passes "$settings" pick PRs stacked; printf '  but single for docs\n' >>"$(file)"
  passes "$settings" back PRs stacked "" ""; has "PRs was changed elsewhere"; is PRs stacked
  exits 2 "$settings" back Review none; exits 2 "$settings" back Setup a b ""
}

a_model_and_its_effort_are_picked_together() {
  passes "$settings" --shared set 'Lead model' 'opus high'
  passes "$settings" pick 'Lead model' 'sonnet high'
  is 'Lead model' sonnet; is 'Lead effort' high
  [[ $(lines) != *"Lead effort"* ]] || fail "it has a line of its own for what all have: $(lines)"
  passes "$settings" pick 'Lead model' 'default xhigh'; is 'Lead model' ""; is 'Lead effort' xhigh
  # Both or none.
  exits 1 "$settings" pick 'Lead model' 'fable hihg'; has "no effort hihg"; is 'Lead model' ""; is 'Lead effort' xhigh
  exits 1 "$settings" pick 'Lead model' 'sonnet for now'; has "such as opus xhigh"
}

# In the words of settings.sh, whatever the commands it runs say before that.
what_cant_be_written_is_said() {
  passes "$settings" set Review skim
  chmod 500 "$(data)/projects"
  exits 1 "$settings" pick Review none
  [[ $(tail -1 <<<"$out") == "settings.sh: couldn't write beside $(file), so it stays as it is" ]] || fail "$out"
  chmod 700 "$(data)/projects"
  export HOME="$T/closed"; mkdir -p "$HOME/.claude/co-herdr"; chmod 500 "$HOME/.claude/co-herdr"
  exits 1 "$settings" pick Review none
  equals "$out" "settings.sh: can't write in $HOME/.claude/co-herdr, so nothing was changed"
  chmod 700 "$HOME/.claude/co-herdr"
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

# field <Key> <n>: that field of its line in the table.
field() { awk -F'\t' -v key="$1" -v n="$2" '$1 == "setting" && $2 == key {print $n}' <<<"$out"; }

the_table_has_all_that_there_is() {
  local key
  passes "$settings" --shared set Review skim
  passes "$settings" --shared add 'English only'
  passes "$settings" set Review thorough
  passes "$settings" set Merge me
  passes "$settings" add 'Setup: npm ci'
  passes "$settings" table
  has $'project\tapp'; has $'file\t'"$(file)"; has $'file\t'"$(shared)"
  equals "$(field Review 5) $(field Review 6) $(field Review 7)" "thorough skim skim"
  equals "$(field Merge 5)|$(field Merge 6)|$(field Merge 7)|$(field Merge 8)" "me||you|alone"
  equals "$(field Workers 3)|$(field Workers 7)|$(field Workers 8)" "Busy at once|none|asked"
  equals "$(field 'Lead effort' 3)|$(field 'Lead effort' 4)|$(field 'Lead effort' 7)" "Lead|effort|default"
  equals "$(field 'Coordinator model' 8)" restart
  has $'choice\tme\tthe coordinator\t'; has $'choice\tnone\tno limit\t'
  has $'rule\tall\tEnglish only'; has $'rule\tproject\tSetup: npm ci'
  equals "$(tail -1 <<<"$out")" end
  has $'place\t- Merge:\t- English only\n'
  # Every setting is there, but for the agent, which the roles have as their tool.
  while IFS= read -r key; do
    [[ $key == Agent ]] || [[ -n $(field "$key" 2) ]] || fail "not in the table: $key"
  done < <(sed -n '/^keys=(/,/)$/p' "$settings" | tr -d '\n' | sed 's/^keys=(//; s/)$//' | xargs -n1)
  equals "$(grep -c $'^setting\t[A-Z][a-z]* tool\t' <<<"$out")" 3
}

# Each choice can be picked, and each has its own help or that for any.
every_choice_in_the_table_can_be_set() {
  local kind value help key="" all
  passes "$settings" table; all=$out
  while IFS=$'\t' read -r kind value _ help _; do
    case $kind in
      setting) key=$value ;;
      choice)
        [[ -n $help ]] || fail "no help: $key $value"
        (( ${#help} <= 107 )) || fail "no longer one line in a pane of 110 columns: $help"
        [[ $key == *" tool" ]] || passes "$settings" pick "$key" "$value" ;;
    esac
  done < <(awk -F'\t' '$1 == "setting" || ($1 == "choice" && $2 != "")' <<<"$all")
}

the_table_marks_what_is_wrong() {
  by_hand Review deep
  passes "$settings" table
  equals "$(field Review 5) $(field Review 8)" "deep own-wrong asked"
}

the_table_outside_a_project_is_for_all_of_them() {
  passes "$settings" --shared set Review none
  mkdir -p "$T/desk"; cd "$T/desk" || exit 1
  passes "$settings" table
  lacks $'project\t'; equals "$(field Review 5)|$(field Review 6)" "|none"
  [[ ! -e $(data)/projects ]] || fail "it made a project of it"
}

looking_at_the_table_writes_nothing() {
  mkdir -p "$(data)/projects"
  printf -- '# app\n\n- Review: skim\n- Setup: npm ci\n' >"$(file)"; cp "$(file)" "$T/before"
  passes "$settings" table
  has $'rule\tproject\tSetup: npm ci'
  equals "$(cat "$(file)")" "$(cat "$T/before")"; [[ ! -e $(notes) ]] || fail "it moved the rules"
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

check the_users_names_work_as_well_as_the_files
check a_flip_keeps_only_what_differs
check a_flip_for_all_projects_keeps_what_the_coordinator_asks_for
check a_flip_says_only_what_there_is_to_know
check a_flip_leaves_the_words_after_a_value
check to_undo_a_flip_writes_back_what_was_there
check to_undo_a_flip_puts_a_line_back_in_its_place
check to_undo_a_flip_leaves_what_someone_else_changed_since
check a_model_and_its_effort_are_picked_together
check what_cant_be_written_is_said
check here_is_a_project_without_a_repository_too
check the_table_has_all_that_there_is
check every_choice_in_the_table_can_be_set
check the_table_marks_what_is_wrong
check the_table_outside_a_project_is_for_all_of_them
check looking_at_the_table_writes_nothing
check now_says_what_the_default_is
finish
