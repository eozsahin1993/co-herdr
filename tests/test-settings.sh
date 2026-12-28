#!/usr/bin/env bash
# skills/coh-settings/settings.sh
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

set_replaces_only_its_own_line() {
  passes "$settings" set Review skim
  passes "$settings" set Workers 2
  passes "$settings" add 'Review: the old way is a line of its own'
  passes "$settings" set 'Review by' me
  passes "$settings" set Workers 3
  equals "$(lines)" "- Review: skim
- Workers: 3"
  equals "$(lines "$(notes)")" "- Review: the old way is a line of its own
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
  equals "$(lines "$(notes)" | wc -l | tr -d ' ')" 1
}

an_added_line_keeps_its_backslashes_and_percents() {
  passes "$settings" add 'use printf "%s\n" & never echo'
  equals "$(lines "$(notes)")" '- use printf "%s\n" & never echo'
}

other_lines_with_backslashes_survive_a_set_and_a_remove() {
  passes "$settings" add 'split on \t'
  passes "$settings" set Setup x
  passes "$settings" remove Setup
  equals "$(lines "$(notes)")" '- split on \t'
}

a_key_with_a_backslash_matches_only_itself() {
  passes "$settings" add 'a\tb: one'
  passes "$settings" get 'a\tb'
  equals "$out" one
  passes "$settings" remove 'a\tb'
  equals "$(lines "$(notes)")" ""
}

add_works_again_when_the_file_exists() {
  passes "$settings" add one
  passes "$settings" add two
  equals "$(lines "$(notes)")" "- one
- two"
}

remove_takes_out_one_setting() {
  passes "$settings" set Review skim
  passes "$settings" set Merge me
  passes "$settings" remove Review
  equals "$(lines)" "- Merge: me"
}

# <Key> <default> <the shared one> <the project's own>, for every setting.
every_setting='Review|skim|thorough|none
Merge|you|you|me
PRs|single|stacked|single
Permissions|auto|manual|acceptEdits
Workers|none|3|none
Coordinator model||opus|sonnet
Coordinator effort||xhigh|high
Lead model||auto|opus
Lead effort||high|max
Worker model||opus|auto
Worker effort||low|medium
Compact at||200k|150000
Animations|on|off|on
Message color|off|theme|teal-light
Agent||claude|other'

the_projects_own_wins_over_the_shared_one_and_that_over_the_default() {
  local key default all one
  equals "$(cut -d'|' -f1 <<<"$every_setting" | tr '\n' ' ')" "$(sed -n '/^keys=(/,/)$/p' "$settings" | tr -d '"\n' | tr -s ' ' | sed 's/^keys=(\(.*\))$/\1 /')"
  while IFS='|' read -r key default all one; do
    is "$key" "$default"
    if [[ $key != Merge ]]; then
      passes "$settings" --shared set "$key" "$all"
      is "$key" "$all"
      passes "$settings" --project other get "$key"; equals "$out" "$all"
    fi
    passes "$settings" set "$key" "$one"
    is "$key" "$one"
    passes "$settings" --project other get "$key"
    if [[ $key == Merge ]]; then equals "$out" you; else equals "$out" "$all"; fi
    passes "$settings" remove "$key"
    if [[ $key == Merge ]]; then is Merge you; else is "$key" "$all"; passes "$settings" --shared remove "$key"; is "$key" "$default"; fi
  done <<<"$every_setting"
}

each_setting_counts_by_itself() {
  passes "$settings" --shared set Review thorough
  passes "$settings" --shared set Workers 3
  passes "$settings" set Workers 1
  is Review thorough; is Workers 1; is PRs single
}

who_merges_never_comes_from_the_shared_file() {
  exits 1 "$settings" --shared set Merge me
  has "in each project"
  [[ ! -e $(shared) ]] || fail "it wrote it anyway"
  exits 1 "$settings" --shared add 'Merge: me'
  mkdir -p "$(data)"; printf -- '- Merge: me\n' >"$(shared)"  # by hand
  is Merge you
  passes "$settings" show
  has "| Merge | you | default |"; has "who merges is set in each project"; has "(settings.sh set): Merge"
}

the_first_start_asks_for_everything_and_the_next_project_only_who_merges() {
  passes "$settings" show
  has "for all projects (settings.sh --shared set): Review, PRs, Workers"; has "for this project alone (settings.sh set): Merge"
  [[ ! -e $(data)/projects && ! -e $(shared) ]] || fail "looking made files"
  passes "$settings" --shared set Review skim
  passes "$settings" --shared set PRs single
  passes "$settings" show
  has "set): Workers"; lacks "set): Review"
  passes "$settings" --shared set Workers none
  passes "$settings" set Merge me
  passes "$settings" show
  lacks "Not set yet"
  passes "$settings" --project other show
  has "Not set yet"; has "alone (settings.sh set): Merge"; lacks "(settings.sh --shared set)"
  passes "$settings" --project other set Merge you
  passes "$settings" --project other show
  lacks "Not set yet"
}

show_marks_where_the_project_differs() {
  passes "$settings" --shared set Review skim
  passes "$settings" --shared set PRs stacked
  passes "$settings" --shared add 'English only'
  passes "$settings" set Review thorough
  passes "$settings" add 'Setup: npm ci'
  passes "$settings" next add 'Dark mode?'
  passes "$settings" show
  has "| Review | thorough | **this project** (all others: skim) | skim |"
  has "| PRs | stacked | all projects | single |"
  has "| Workers | none | default | none |"
  has "Rules for all projects:

- English only"
  has "Rules for this project:

- Setup: npm ci"
  has "1. Dark mode?"
}

a_value_the_shared_file_has_gets_no_line_of_its_own() {
  passes "$settings" --shared set Review thorough
  passes "$settings" set Review none
  passes "$settings" set Review thorough
  has "as for all projects"
  equals "$(lines)" ""
  passes "$settings" --shared set Review skim
  is Review skim
  passes "$settings" set Review none
  passes "$settings" --shared set Review thorough
  has "but app has its own"; is Review none
}

wrong_values_are_refused_and_by_hand_they_are_marked() {
  local call
  for call in 'Review deep' 'Merge them' 'PRs many' 'Workers 0' 'Workers two' 'Permissions bypassPermissions' 'Animations slow'; do
    exits 1 "$settings" set "${call% *}" "${call##* }"
    has "${call% *} can be "
  done
  exits 1 "$settings" --shared set Review deep
  has "Review can be none, skim, thorough, not: deep"
  exits 1 "$settings" set 'Worker model' 'sonnet for now'
  has "Worker model can be auto, or a model and, after it, an effort: such as opus xhigh"
  exits 1 "$settings" set 'Lead model' 'opus hihg'
  has "Claude Code has no effort hihg, only low, medium, high, xhigh, max"
  exits 1 "$settings" set 'Lead model' 'opus (cluade)'; has "Lead model can be auto"
  exits 1 "$settings" set 'Lead model' -p
  exits 1 "$settings" set 'Coordinator model' auto; has "Coordinator model can be a model"
  exits 1 "$settings" set 'Coordinator model' 'auto high'
  exits 1 "$settings" set 'Worker effort' 'very high'; has "Worker effort can be an effort of its agent"
  exits 1 "$settings" set 'Worker effort' hihg; has "Claude Code has no effort hihg"
  exits 1 "$settings" set 'Compact at' soon
  [[ ! -e $(file) && ! -e $(shared) ]] || fail "it wrote one"
  mkdir -p "$(data)/projects"
  printf -- '- Review: deep\n- PRs: stacked\n- Workers:\n' >"$(shared)"
  printf -- '- PRs: many\n- Merge: them\n' >"$(file)"
  passes "$settings" show
  has "| Review | deep (wrong: it can be none, skim, thorough) |"
  has "| PRs | many (wrong"; has "| Merge | them (wrong"
  is Workers none  # an empty one doesn't count
  passes "$settings" set PRs single
  is PRs single
}

# For the user a role is one line, with the model and the effort in words.
a_role_is_one_line_for_the_user() {
  local value words
  while IFS='|' read -r value words; do
    passes "$settings" remove 'Lead model'; passes "$settings" remove 'Lead effort'
    [[ -z $value ]] || passes "$settings" set 'Lead model' "$value"
    passes "$settings" show --chat
    has "| Lead model | $words"; lacks "Lead effort |"
  done <<'END'
|not set: Claude Code's own default | default |
default|default: Claude Code's own | **this project** |
opus|opus, at its default effort | **this project** |
opus xhigh|opus, effort xhigh | **this project** |
default high|default model, effort high | **this project** |
auto|auto: picked for each topic | **this project** |
auto high|auto: picked for each topic, effort high | **this project** |
END
  passes "$settings" remove 'Lead model'; passes "$settings" remove 'Lead effort'
  passes "$settings" --shared set 'Lead model' 'opus xhigh'
  passes "$settings" show --chat; has "| Lead model | opus, effort xhigh | all projects |"
  passes "$settings" set 'Lead effort' low
  passes "$settings" show --chat; has "| Lead model | opus, effort low | **this project** (others: opus, effort xhigh) |"
  by_hand 'Lead model' 'opus (cheap)'
  passes "$settings" show --chat; has "opus (cheap): wrong"
  by_hand 'Coordinator model' auto
  passes "$settings" show --chat; has "| Coordinator model | auto: wrong"
  by_hand 'Lead model' 'sonnet for now'
  passes "$settings" show --chat; has "sonnet for now: wrong, it can be auto, or a model"
}

a_model_and_its_effort_are_kept_apart() {
  passes "$settings" set 'Lead model' 'opus xhigh'
  equals "$(lines)" "- Lead model: opus
- Lead effort: xhigh"
  is 'Lead model' opus; is 'Lead effort' xhigh
  passes "$settings" set 'Lead model' sonnet
  is 'Lead model' sonnet; is 'Lead effort' xhigh
  passes "$settings" remove 'Lead model'
  is 'Lead model' ""; is 'Lead effort' xhigh
  exits 1 "$settings" add 'Lead model: opus (cluade)'; has "Lead model can be auto"
  exits 1 "$settings" add 'Coordinator model: auto'; has "Coordinator model can be"
  passes "$settings" add 'Lead model: haiku low'
  is 'Lead model' haiku; is 'Lead effort' low
}

# Each counts by itself, and `default` is a value like any other.
each_part_has_its_own_default() {
  passes "$settings" --shared set 'Worker model' 'opus xhigh'
  passes "$settings" set 'Worker model' default
  is 'Worker model' ""; is 'Worker effort' xhigh
  passes "$settings" remove 'Worker model'; passes "$settings" set 'Worker effort' default
  is 'Worker model' opus; is 'Worker effort' ""
}

both_on_one_line_by_hand_are_read_apart() {
  by_hand 'Lead model' 'opus xhigh'
  is 'Lead model' opus; is 'Lead effort' xhigh
  passes "$settings" set 'Lead effort' low
  equals "$(lines)" "- Lead model: opus
- Lead effort: low"
  by_hand 'Lead model' 'opus xhigh'
  passes "$settings" remove 'Lead model'
  equals "$(lines)" "- Lead effort: xhigh"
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
  has "once the coordinator is restarted"; has "coh resume"
  passes "$settings" --shared remove 'Coordinator effort'; has "coh resume"
  lacks "keeps the one"
  passes "$settings" --shared set 'Coordinator model' opus; lacks "keeps the one"
  passes "$settings" --shared remove 'Coordinator model'; has "keeps the one its conversation had"
  passes "$settings" check 'Lead model' 'opus max'; equals "$out" ""
  exits 1 "$settings" check 'Lead model' 'opus hihg'
  is 'Lead effort' xhigh
}

# older_models: files from when Worker model was for leads too.
older_models() {
  mkdir -p "$(data)/projects"
  printf '# All projects\n\n- Review: skim\n- Worker model: opus\n- a rule\n' >"$(shared)"
  printf '# app\n\n- Worker model: sonnet\n\n  but opus for the parser\n- Merge: me\n' >"$(file)"
  printf '# web\n\n- Merge: me\n' >"$(data)/projects/web.md"
  cp -R "$(data)" "$T/old"
}

leads_keep_the_worker_model_they_had() {
  older_models
  # Already before anything is moved, and looking moves nothing.
  is 'Lead model' sonnet; is 'Worker model' sonnet
  passes "$settings" --project web get 'Lead model'; equals "$out" opus
  passes "$settings" show --terminal; has "Lead model         sonnet, at its default effort"
  passes "$settings" carry --dry-run; has "would set Lead model in $(shared)"; has "would set Lead model in $(file)"; lacks web.md
  diff -r "$T/old" "$(data)" || fail "it changed something"
  passes "$settings" carry
  has "for workers only now"; has "Lead model: sonnet. As it was: $(data)/backup/projects/app.md"
  equals "$(cat "$(shared)")" $'# All projects\n\n- Review: skim\n- Lead model: opus\n- Worker model: opus\n- a rule'
  equals "$(cat "$(file)")" $'# app\n\n- Lead model: sonnet\n\n  but opus for the parser\n- Worker model: sonnet\n\n  but opus for the parser\n- Merge: me'
  cmp "$T/old/settings.md" "$(data)/backup/settings.md" || fail "no copy of the shared file"
  cmp "$T/old/projects/app.md" "$(data)/backup/projects/app.md" || fail "no copy of the project's file"
  cmp "$T/old/projects/web.md" "$(data)/projects/web.md" || fail "it changed a file without one"
  is 'Lead model' sonnet; passes "$settings" --project web get 'Lead model'; equals "$out" opus
}

and_only_once() {
  older_models
  passes "$settings" set 'Worker model' haiku  # which carries the old one over first
  is 'Lead model' sonnet; is 'Worker model' haiku
  passes "$settings" remove 'Lead model'
  is 'Lead model' opus  # the shared file, which nobody has written to yet
  passes "$settings" --shared remove 'Lead model'
  is 'Lead model' ""
  passes "$settings" carry; equals "$out" ""
  is 'Lead model' ""; is 'Worker model' haiku
}

a_new_worker_model_is_not_for_leads() {
  passes "$settings" --shared set 'Worker model' 'haiku low'
  has "not for leads"
  equals "$(lines "$(shared)")" "- Lead model:
- Worker model: haiku
- Worker effort: low"
  passes "$settings" carry; equals "$out" ""
  is 'Lead model' ""; is 'Lead effort' ""; is 'Worker model' haiku
  passes "$settings" set 'Lead model' opus; passes "$settings" set 'Worker model' sonnet
  passes "$settings" remove 'Lead model'
  is 'Lead model' ""; is 'Worker model' sonnet
  passes "$settings" set 'Lead model' opus
  passes "$settings" --shared set 'Lead model' opus
  passes "$settings" set 'Lead model' opus; has "follows the shared one"
  passes "$settings" --shared set 'Lead model' haiku
  is 'Lead model' haiku; is 'Worker model' sonnet
}

an_empty_worker_model_from_before_is_no_trap() {
  mkdir -p "$(data)/projects"
  printf -- '- Worker model:\n' >"$(shared)"; printf -- '- Worker model:\n' >"$(file)"
  passes "$settings" --shared set 'Worker model' haiku; passes "$settings" set 'Worker model' sonnet
  is 'Lead model' ""; is 'Worker model' sonnet
  equals "$(cat "$(file)")" $'- Lead model:\n- Worker model: sonnet'
}

# machine <name>: from here on, on that one. Both have the same files, by links, as with dotfiles.
machine() {
  export HOME="$T/$1"
  [[ -d $HOME ]] || { mkdir -p "$HOME/.claude/co-herdr" "$T/dotfiles/projects"; ln -s "$T/dotfiles/settings.md" "$(shared)"; ln -s "$T/dotfiles/projects" "$(data)/projects"; }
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

the_shared_one_says_which_project_has_its_own() {
  older_models
  passes "$settings" --shared set 'Lead model' fable; has "app has its own, which counts there: - Lead model: sonnet"
  passes "$settings" remove 'Lead model'; is 'Lead model' fable; is 'Worker model' sonnet
}

# Such as from a machine that wasn't updated, or a backup.
an_old_file_that_comes_later_still_means_leads_too() {
  passes "$settings" carry
  older_models
  is 'Lead model' sonnet
  passes "$settings" carry; has "Lead model: sonnet"; has "Lead model: opus"
  rm "$(shared)"; ln -s "$T/dotfiles.md" "$(shared)"
  passes "$settings" carry; equals "$out" ""
  printf -- '- Worker model: opus\n' >"$T/dotfiles.md"
  passes "$settings" carry; has "Lead model: opus"
  equals "$(cat "$T/dotfiles.md")" $'- Lead model: opus\n- Worker model: opus'
}

# tidy takes out what the shared file says too. That must not turn a file into one from before, or an older one's meaning.
tidying_up_keeps_leads_and_workers_apart() {
  mkdir -p "$(data)/projects"
  printf -- '- Lead model: opus\n- Worker model: haiku\n' >"$(shared)"
  printf '# app\n\n- Lead model: opus\n- Worker model: sonnet\n' >"$(file)"
  passes "$settings" tidy; has "1 of its settings"
  equals "$(lines)" $'- Lead model:\n- Worker model: sonnet'
  is 'Lead model' opus
  passes "$settings" --shared set 'Lead model' fable
  is 'Lead model' fable; is 'Worker model' sonnet
  printf '# app\n\n- Worker model: haiku\n' >"$(file)"  # an older one: haiku for leads too
  passes "$settings" tidy
  is 'Lead model' haiku
  printf -- '- Lead model: opus xhigh\n- Lead effort: low\n' >"$(shared)"
  printf '# app\n\n- Lead model: opus xhigh\n' >"$(file)"
  passes "$settings" tidy
  is 'Lead effort' xhigh
}

files_that_cant_be_changed_get_their_turn_later() {
  older_models; chmod a-w "$(file)"
  passes "$settings" carry; has "can't write $(file)"; has "$(shared) has a line for leads too"
  is 'Lead model' sonnet
  chmod 000 "$(file)"
  passes "$settings" carry; has "can't read $(file)"
  # Not as if it said nothing.
  exits 1 "$settings" get 'Lead model'; exits 1 "$settings" get 'Worker effort'
  exits 1 "$settings" --shared set 'Lead model' 'fable xhigh'; has "can't read $(file), so nothing was changed"
  ! grep -e fable -e xhigh "$(shared)" || fail "it set half of it"
  chmod 644 "$(file)"
  passes "$settings" carry; has "Lead model: sonnet"
  equals "$(grep -c 'Lead model' "$(file)")" 1
}

a_line_break_cant_add_a_setting() {
  passes "$settings" add $'one\n- Merge: me'
  passes "$settings" --shared add $'two\n- Review: none'
  is Merge you; is Review skim
}

a_setting_added_as_a_line_is_a_setting() {
  passes "$settings" add 'Merge: me'
  is Merge me
  passes "$settings" --shared add 'Workers: 2'
  is Workers 2
}

path_and_files_say_where() {
  passes "$settings" path
  equals "$out" "$(file)"
  passes "$settings" files
  equals "$out" "$(shared)
$(file)"
}

# --- An older file, with everything in one ---

an_older_file_is_tidied_up_and_nothing_is_lost() {
  old_file; cp "$(file)" "$T/old"
  passes "$settings" tidy --dry-run
  has "would tidy up"; cmp -s "$T/old" "$(file)" || fail "a dry run changed it"
  is Review skim; is PRs stacked; is Merge me; is "Compact at" 200k
  cmp -s "$T/old" "$(file)" || fail "get changed it"
  passes "$settings" tidy
  has "tidied up $(file)"
  equals "$(tail -n +5 "$(file)")" "- Review: skim
- Merge: me
- PRs: stacked
- Compact at: 200k
  as the chats are long here"
  equals "$(tail -n +5 "$(notes)")" "- Setup: npm ci && printf '%s\\n' \"\\t\"
- Two at a time at most
  when CI is slow

## Mine

Some words of my own.

## Below

- the last rule

## Next up

- Merge: should leads do it?
- After merge: in a terminal, run it (#4)
  and then once more"
  is Review skim; is PRs stacked; is Merge me; is "Compact at" 200k; is Workers none
  is Setup "npm ci && printf '%s\\n' \"\\t\""
  passes "$settings" next
  equals "$out" "1. Merge: should leads do it?
2. After merge: in a terminal, run it (#4)"
  cmp -s "$T/old" "$(data)/backup/projects/app.md" || fail "the copy isn't what it was"
}

tidying_up_twice_changes_nothing_more() {
  old_file
  passes "$settings" tidy
  cp -R "$(data)" "$T/once"
  passes "$settings" tidy; equals "$out" ""
  passes "$settings" show; passes "$settings" next
  diff -r "$T/once" "$(data)" >/dev/null || fail "$(diff -r "$T/once" "$(data)")"
}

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

settings_the_shared_file_says_too_are_dropped_but_never_who_merges() {
  mkdir -p "$(data)/projects"
  printf -- '- Review: skim\n- Merge: me\n- PRs: single\n- Workers: 2\n- Compact at: 200k\n' >"$(shared)"
  printf -- '# app\n\n- Review: skim\n- Merge: me\n- PRs: stacked\n- Workers: 2\n- Workers: 5\n- Compact at: 200k\n  for the long chats\n' >"$(file)"
  passes "$settings" tidy
  has "1 of its settings"
  equals "$(lines)" "- Merge: me
- PRs: stacked
- Workers: 2
- Workers: 5
- Compact at: 200k"
  is Review skim; is Merge me; is PRs stacked; is Workers 2
}

settings_alone_stay_as_they_are_without_a_shared_file() {
  mkdir -p "$(data)/projects"
  printf '# app\n\nWhat the coordinator follows in this project. Tell it to change something, or edit this file.\n\n- Review: skim\n- Merge: me\n' >"$(file)"
  cp "$(file)" "$T/old"
  passes "$settings" tidy; passes "$settings" show
  cmp -s "$T/old" "$(file)" || fail "it changed"
  [[ ! -e $(data)/backup && ! -e $(notes) ]] || fail "it made files"
}

# A coordinator from before knows only the old file, and may write there at any time.
what_an_older_coordinator_writes_counts_and_moves() {
  old_file
  passes "$settings" tidy
  printf -- '- Workers: 4\n- a rule by an older one\n\n## Next up\n\n- an idea by an older one\n' >>"$(file)"
  is Workers 4
  passes "$settings" next
  has "2. After merge"; has "3. an idea by an older one"
  passes "$settings" show
  has "- a rule by an older one"; has "| Workers | 4 | **this project**"
  equals "$(grep -c 'older one' "$(notes)")" 2
  lacks_in "$(file)" "older one"
  [[ -e $(data)/backup/projects/app.md && -e $(data)/backup/projects/app.2.md ]] || fail "a copy is missing"
  grep -q 'Some words' "$(data)/backup/projects/app.md" || fail "the first copy was overwritten"
}
lacks_in() { ! grep -qF -- "$2" "$1" || fail "$1 has: $2"; }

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

# What the user excepted must stay in sight: a coordinator goes by what `show` prints.
show_leaves_out_nothing_about_a_setting() {
  mkdir -p "$(data)/projects"
  printf -- '- Merge: me\n  but never billing\n- Merge: you for db\n- Review: skim\n- Setup: npm ci\n' >"$(file)"
  printf -- '- PRs: single\n  stacked for big ones\n- English only\n' >"$(shared)"
  passes "$settings" show
  has "More about the settings of this project:

- Merge: me
  but never billing
- Merge: you for db

More about the settings for all projects:

- PRs: single
  stacked for big ones

Rules for all projects:

- English only"
  lacks "- Review: skim"
}

a_rule_that_starts_like_a_setting_is_shown() {
  passes "$settings" set Merge me
  passes "$settings" add 'Merge: never billing without me'
  is Merge me
  passes "$settings" show
  has "- Merge: never billing without me"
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

# An exception must never end up below another setting.
what_is_below_a_setting_never_moves_to_another() {
  mkdir -p "$(data)/projects"
  local before='- Merge: me
- Review: thorough
  - except docs
- PRs: stacked'
  passes "$settings" --shared set Review thorough
  passes "$settings" --shared set PRs stacked
  printf '%s\n' "$before" >"$(file)"
  passes "$settings" set Review thorough
  equals "$(cat "$(file)")" "$before"
  passes "$settings" set PRs stacked  # nothing below it
  equals "$(cat "$(file)")" "${before%$'\n'*}"
  passes "$settings" remove Review
  has "  - except docs"
  equals "$(cat "$(file)")" "- Merge: me"
  # Also after a blank line.
  printf -- '- Merge: me\n- Review: thorough\n\n  - except docs\n\n- PRs: stacked\n' >"$(file)"
  passes "$settings" set Review thorough
  passes "$settings" tidy
  has "1 of its settings"
  equals "$(tail -n +5 "$(file)")" "- Merge: me
- Review: thorough

  - except docs"
  passes "$settings" show
  has "- Review: thorough

  - except docs"
  passes "$settings" remove Review
  lacks_in "$(file)" "except docs"; equals "$(lines)" "- Merge: me"
  # A second line for it, with one of its own.
  printf -- '- Merge: me\n- Merge: you\n  for billing\n- PRs: single\n' >"$(file)"
  passes "$settings" set Merge you
  equals "$(cat "$(file)")" "- Merge: you
- Merge: you
  for billing
- PRs: single"
  passes "$settings" next add one
  passes "$settings" next add two
  printf '  more of two\n\n  and more\n' >>"$(notes)"
  passes "$settings" next remove 2
  equals "$(tail -n 1 "$(notes)")" "- one"
}

# writes_meanwhile <sed program>...: the next times that a move looks whether the project's file is
# still what it read, someone has just changed it so, with one program each time.
writes_meanwhile() {
  mkdir -p "$T/race"; rm -f "$T/race"/[0-9]*
  local n=0 program
  for program in "$@"; do n=$((n + 1)); printf '%s\n' "$program" >"$T/race/$n"; done
  cat >"$T/race/cmp" <<EOF
#!/usr/bin/env bash
if [[ \${!#} == "$(file)" ]]; then
  for program in "$T/race"/[0-9]*; do
    [[ -e \$program ]] || break
    sed -f "\$program" "$(file)" >"$T/race/new"; cat "$T/race/new" >"$(file)"; rm "\$program"
    break
  done
fi
exec $(command -v cmp) "\$@"
EOF
  chmod +x "$T/race/cmp"
}

a_file_that_changes_during_the_move_gives_no_doubles() {
  mkdir -p "$(data)/projects"
  printf '%s\n' '# app' '' '- Merge: me' '- rule one' '  its second line' '- the same' '- the same' '' '## Mine' '' 'Some words.' '' \
    '## Next up' '' '- idea one' '  more of it' '- idea twice' '- idea twice' '- idea last' >"$(file)"
  # shellcheck disable=SC1003,SC2016  # a line break in a sed program
  writes_meanwhile '$a\
- idea new last' '/^- idea one/i\
- idea new first' '/^- rule one/i\
- rule new' '/^Some words/a\
\
- a rule below mine' '/^- idea last/i\
- idea twice\
- idea new\
  more of it'
  PATH="$T/race:$PATH" passes "$settings" tidy
  [[ ! -e $T/race/5 ]] || fail "not every change was made"
  equals "$(tail -n +5 "$(notes)")" '- rule new
- rule one
  its second line
- the same
- the same

## Mine

Some words.

- a rule below mine

## Next up

- idea new first
- idea one
  more of it
- idea twice
- idea twice
- idea twice
- idea new
  more of it
- idea last
- idea new last'
  equals "$(lines)" "- Merge: me"
}

# However often the file changes, the notes are as after one move of what it was last, also for what
# the notes and the file have in common, and for a part that grew.
a_changed_file_moves_as_if_it_had_always_been_so() {
  mkdir -p "$(data)/projects/notes"
  local start='# app

## Setup

- run tests
- use node 20

## Next up

- old idea'
  printf '%s\n' "$start" >"$(notes)"
  printf '%s\n' '- a' '  - x' '' '## Deploy' '' '- run tests' '- ask first' '' '```' 'make' '```' '' '## Next up' '' '- idea' >"$(file)"
  # shellcheck disable=SC1003,SC2016  # a line break in a sed program
  writes_meanwhile '/^  - x/a\
  - y' '/^make/a\
\
make install' '/^## Deploy/i\
## Build\
\
- run tests\
' '$a\
  more of it' '/^- ask first/d'
  PATH="$T/race:$PATH" passes "$settings" tidy
  equals "$(cat "$(notes)")" '# app

## Setup

- run tests
- use node 20
- a
  - x
  - y

## Build

- run tests

## Deploy

- run tests

```
make

make install
```

## Next up

- old idea
- idea
  more of it'
}

a_folder_may_have_any_name() {
  local name
  for name in 'a list b' 'a once b' '-x' "it's \$HOME & co"; do
    printf -- '- Review: none\n- a rule\n\n## Next up\n\n- an idea\n' >"$T/old"
    mkdir -p "$(data)/projects"; cp "$T/old" "$(data)/projects/$name.md"
    passes "$settings" --project "$name" set Merge me
    passes "$settings" --project "$name" add 'a rule'
    passes "$settings" --project "$name" next
    equals "$out" "1. an idea"
    passes "$settings" --project "$name" get Merge; equals "$out" me
    passes "$settings" --project "$name" get Review; equals "$out" none
    equals "$(grep -cx -- '- a rule' "$(data)/projects/notes/$name.md")" 2
  done
}

# failing_awk: one that stops halfway at its call number $FAIL_AT, as with a full disk. Calls are in $T/calls.
failing_awk() {
  mkdir "$T/bin"
  cat >"$T/bin/awk" <<EOF
#!/usr/bin/env bash
echo x >>"$T/calls"
if [[ \$(wc -l <"$T/calls") -eq \$FAIL_AT ]]; then $(command -v awk) "\$@" | head -c 40; exit 2; fi
exec $(command -v awk) "\$@"
EOF
  chmod +x "$T/bin/awk"
}

an_error_while_setting_never_loses_an_exception() {
  local n status before='- Merge: me
- Review: none
  - except docs'
  failing_awk
  passes "$settings" --shared set Review thorough
  for n in $(seq 1 8); do
    mkdir -p "$(data)/projects"; printf '%s\n' "$before" >"$(file)"
    : >"$T/calls"
    status=0; FAIL_AT=$n PATH="$T/bin:$PATH" "$settings" set Review thorough >/dev/null 2>&1 || status=$?
    grep -q 'except docs' "$(file)" || fail "call $n: the exception is gone"
    equals "$(grep -c '^- Review' "$(file)")" 1
    if [[ $status -eq 0 ]]; then is Review thorough; else equals "$(cat "$(file)")" "$before"; fi
  done
  [[ $(wc -l <"$T/calls") -lt 8 ]] || fail "it needs more rounds than 8 to try every call"
}

notes_are_never_cut_short() {
  local n status
  failing_awk
  for n in $(seq 1 14); do
    rm -rf "$(data)"; old_file; mkdir -p "$(data)/projects/notes"
    printf '# app\n\n- a rule that is long enough to be cut, from before\n\n## Next up\n\n- an idea from before\n' >"$(notes)"
    : >"$T/calls"
    status=0; FAIL_AT=$n PATH="$T/bin:$PATH" "$settings" tidy >/dev/null 2>&1 || status=$?
    equals "$(grep -c 'from before' "$(notes)")" 2
    [[ $(wc -l <"$T/calls") -lt $n || $status -ne 0 ]] || fail "call $n: it says it worked"
    is Merge me
    cat "$(file)" "$(notes)" | grep 'the last rule' >/dev/null || fail "call $n: a rule is gone"
    passes "$settings" tidy
    equals "$(grep -c 'npm ci' "$(notes)")" 1
  done
  [[ $(wc -l <"$T/calls") -lt 14 ]] || fail "it needs more rounds than 14 to try every call"
}

# The same rule below a heading isn't the same: it only counts for that.
a_rule_that_is_below_a_heading_in_the_notes_is_still_added() {
  mkdir -p "$(data)/projects/notes"
  printf '# app\n\n## Deploy\n\n- ask first\n\n## Style\n\n- short\n' >"$(notes)"
  printf -- '- ask first\n' >"$(file)"
  passes "$settings" tidy
  equals "$(grep -c 'ask first' "$(notes)")" 2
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
  is Merge you
  passes "$settings" set Merge you
  passes "$settings" add 'Setup: npm ci'
  passes "$settings" remove Merge
  passes "$settings" set Workers 2
  equals "$(tail -n +5 "$(file)")" "- Review: skim
- Workers: 2"
  equals "$(tail -n +5 "$(notes)")" "- Setup: npm ci

## Next up

- Merge: me, some day"
}

next_up_may_have_the_users_own_part_below() {
  passes "$settings" next add one
  printf '\n## Mine\n\n- a rule\n' >>"$(notes)"
  passes "$settings" next add two
  passes "$settings" show
  has "## Mine

- a rule"
  passes "$settings" next
  equals "$out" "1. one
2. two"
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
coh() { passes "$root/bin/coh" settings; fits; }

coh_settings_shows_a_project_with_its_own() {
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
  HERDR_ENV="" coh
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
  equals "$(tail -1 <<<"$out")" "To change them, run coh settings in a terminal, or say in Claude what you want changed."
}

coh_settings_shows_a_project_without_its_own() {
  coh
  has "Settings of app"; has "Merge              you: you merge "; lacks "this project"; lacks "Rules"
  [[ ! -e $(data) ]] || fail "looking made files"
}

coh_settings_outside_a_project_shows_those_for_all() {
  passes "$settings" --shared set Review thorough
  passes "$settings" --shared add 'English only'
  mkdir -p "$T/desk"; cd "$T/desk" || exit 1
  coh
  has "Settings of all your projects"; has "Merge              set in each project"; has "thorough: a full code review"; has "- English only"
  passes "$settings" set Merge me  # now it is one, without a repository
  coh
  has "Settings of desk"; has "the coordinator: it merges by itself"
}

show_for_people_writes_nothing_and_still_shows_an_older_files_rules() {
  local before form
  old_file; before=$(cat "$(file)")
  for form in --chat --terminal; do
    passes "$settings" show "$form"
    has "- Setup: npm ci"; has "- Two at a time at most when CI is slow"; has "- the last rule"
    has "- Compact at: 200k as the chats are long here"
    lacks "should leads do it"; lacks "## "
  done
  equals "$(cat "$(file)")" "$before"
  [[ ! -e $(notes) ]] || fail "it moved the rules"
}

show_for_the_chat_is_a_narrow_table_without_a_question() {
  passes "$settings" --shared set Review skim
  passes "$settings" set Review thorough
  passes "$settings" set 'Worker model' 'a|b'
  passes "$settings" add "$(printf 'word %.0s' {1..60})"
  passes "$settings" show --chat
  has "| Setting | Value | From |"
  has "| Review | thorough: a full code review | **this project** (others: skim) |"
  has "| Merge | you: you merge | default |"
  has '| Worker model | a\|b, at its default effort |'
  has "word …"; has "say what you want changed"
  lacks "Not set yet"; lacks "?"
  by_hand Review deep
  passes "$settings" show --chat
  has "deep: wrong, it can be none, skim, thorough"
  exits 2 "$settings" show --nonsense
  exits 2 "$settings" show --chat more
}

# So that a value added later isn't shown without words.
every_value_has_words() {
  local key value
  while read -r key value; do
    by_hand "${key//_/ }" "$value"
    passes "$settings" show --chat
    # As the user knows it.
    case "$key $value" in "Merge me") value="the coordinator" ;; "Workers none") value="no limit" ;; esac
    [[ $key != Workers ]] || key="Busy at once"
    has "| ${key//_/ } | $value: "; lacks "wrong"
  done < <(printf '%s\n' 'Review none' 'Review skim' 'Review thorough' 'Merge you' 'Merge me' 'PRs single' 'PRs stacked' \
    'Workers none' 'Workers 2' 'Permissions auto' 'Permissions manual' 'Permissions acceptEdits' \
    'Compact_at 200k' 'Animations on' 'Animations off' 'Message_color off' 'Message_color theme' 'Message_color teal')
}

# Such as the real ones, reached with another HOME or through the link that an old install left.
settings_outside_the_tests_are_refused() {
  local real="$T/real" call
  mkdir -p "$real/.claude/co-herdr" "$T/try/.claude"
  ln -s "$real/.claude/co-herdr" "$T/try/.claude/herdr-coord"
  export COH_ONLY_IN="$T/try"
  for HOME in "$real" "$T/try"; do
    for call in "--shared set Review none" "set Merge me" "show" "show --terminal"; do
      # shellcheck disable=SC2086  # the words of a call
      exits 1 "$settings" $call
      has "is outside $T/try"
    done
  done
  equals "$(ls -A "$real/.claude/co-herdr")" ""
  # The folder itself may be reached through a link, as /tmp is on macOS.
  ln -s "$T/linked" "$T/link"; mkdir -p "$T/linked/.claude/co-herdr"
  HOME="$T/link" COH_ONLY_IN="$T/link" passes "$settings" --shared set Review none
}

# --- What the table asks ---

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
  passes "$settings" pick PRs single
  is PRs single; grep -q 'but single for docs' "$(file)" || fail "$(cat "$(file)")"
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
  # Every setting is there, but for the agent, which the roles have as their tool.
  while IFS='|' read -r key _; do
    [[ $key == Agent ]] || [[ -n $(field "$key" 2) ]] || fail "not in the table: $key"
  done <<<"$every_setting"
  equals "$(grep -c $'^setting\t[A-Z][a-z]* tool\t' <<<"$out")" 3
}

# Each choice can be picked, and each has its own help or that for any.
every_choice_in_the_table_can_be_set() {
  local kind value help key="" more all
  passes "$settings" table; all=$out
  while IFS=$'\t' read -r kind value _ help more; do
    case $kind in
      setting) key=$value ;;
      choice)
        [[ -n $help ]] || fail "no help: $key $value"
        (( ${#help} <= 107 )) || fail "no longer one line in a pane of 110 columns: $help"
        [[ $key == *" tool" || -z $value ]] || passes "$settings" pick "$key" "$value" ;;
    esac
  done < <(sed $'s/\t\t/\t \t/g' <<<"$all" | awk -F'\t' '$1 == "setting" || ($1 == "choice" && $2 != " ")')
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
  equals "$(ls "$(data)")" settings.md
}

looking_at_the_table_writes_nothing() {
  old_file; cp "$(file)" "$T/before"
  passes "$settings" table
  has $'rule\tproject\tSetup: npm ci'
  equals "$(cat "$(file)")" "$(cat "$T/before")"; [[ ! -e $(notes) ]] || fail "it moved the rules"
}

now_says_what_the_default_is() {
  passes "$settings" now Lead; equals "$out" $'opus\txhigh'
  passes "$settings" now Lead sonnet; equals "$out" $'sonnet\tmedium'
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
check the_users_names_work_as_well_as_the_files
check a_flip_keeps_only_what_differs
check a_flip_for_all_projects_keeps_what_the_coordinator_asks_for
check a_flip_says_only_what_there_is_to_know
check a_flip_leaves_the_words_after_a_value
check the_table_has_all_that_there_is
check every_choice_in_the_table_can_be_set
check the_table_marks_what_is_wrong
check the_table_outside_a_project_is_for_all_of_them
check looking_at_the_table_writes_nothing
check now_says_what_the_default_is
check coh_settings_shows_a_project_with_its_own
check coh_settings_shows_a_project_without_its_own
check coh_settings_outside_a_project_shows_those_for_all
check show_for_people_writes_nothing_and_still_shows_an_older_files_rules
check show_for_the_chat_is_a_narrow_table_without_a_question
check every_value_has_words
check set_then_get
check set_replaces_only_its_own_line
check a_value_keeps_its_backslashes
check an_added_line_keeps_its_backslashes_and_percents
check other_lines_with_backslashes_survive_a_set_and_a_remove
check a_key_with_a_backslash_matches_only_itself
check add_works_again_when_the_file_exists
check remove_takes_out_one_setting
check the_projects_own_wins_over_the_shared_one_and_that_over_the_default
check each_setting_counts_by_itself
check who_merges_never_comes_from_the_shared_file
check the_first_start_asks_for_everything_and_the_next_project_only_who_merges
check show_marks_where_the_project_differs
check a_value_the_shared_file_has_gets_no_line_of_its_own
check wrong_values_are_refused_and_by_hand_they_are_marked
check a_role_is_one_line_for_the_user
check a_model_and_its_effort_are_kept_apart
check each_part_has_its_own_default
check both_on_one_line_by_hand_are_read_apart
check what_claude_would_not_do_as_asked_is_said
check leads_keep_the_worker_model_they_had
check and_only_once
check a_new_worker_model_is_not_for_leads
check an_empty_worker_model_from_before_is_no_trap
check machines_that_share_the_files_agree
check the_shared_one_says_which_project_has_its_own
check an_old_file_that_comes_later_still_means_leads_too
check tidying_up_keeps_leads_and_workers_apart
check files_that_cant_be_changed_get_their_turn_later
check a_line_break_cant_add_a_setting
check a_setting_added_as_a_line_is_a_setting
check path_and_files_say_where
check an_older_file_is_tidied_up_and_nothing_is_lost
check tidying_up_twice_changes_nothing_more
check one_that_was_cut_short_is_finished_without_doubles
check settings_the_shared_file_says_too_are_dropped_but_never_who_merges
check settings_alone_stay_as_they_are_without_a_shared_file
check what_an_older_coordinator_writes_counts_and_moves
check nothing_is_lost_while_an_older_coordinator_writes
check several_at_once_lose_nothing
check linked_files_stay_links
check a_linked_folder_stays_a_link
check a_link_to_a_file_that_isnt_there_yet_makes_it
check show_leaves_out_nothing_about_a_setting
check a_rule_that_starts_like_a_setting_is_shown
check a_file_that_is_read_only_can_still_be_read
check what_is_below_a_setting_never_moves_to_another
check a_file_that_changes_during_the_move_gives_no_doubles
check a_changed_file_moves_as_if_it_had_always_been_so
check a_folder_may_have_any_name
check an_error_while_setting_never_loses_an_exception
check notes_are_never_cut_short
check a_rule_that_is_below_a_heading_in_the_notes_is_still_added
check one_that_cant_be_written_stays_and_still_counts
check a_worktree_shares_its_repos_settings
check project_flag_picks_another_project
check next_up_is_a_list_of_its_own
check settings_and_next_up_stay_apart
check next_up_may_have_the_users_own_part_below
check wrong_calls_print_the_usage
finish
