#!/usr/bin/env bash
# heel help, as the command bin/heel has it: that each way to ask for it shows it and starts nothing, and the line that a mistake gets.
# What it says is tested in dashboard/src/help/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

heel="$root/bin/heel"
commands="init name open resume report usage settings layout key sidebar bar update uninstall --version help"
nothing_opened() { not_called " create "; not_called "agent start"; }

help_works_for_each_command() {
  local command shown
  for command in $commands; do
    passes "$heel" help "$command"
    has "heel ${command/#name/<name>}"
    [[ $command == help ]] || lacks "  heel init "
    shown=$out
    passes "$heel" "${command/#name/web}" --help
    [[ $command == help ]] || equals "$out" "$shown"
  done
  passes "$heel" help "<name>"
  nothing_opened
}

asking_for_help_starts_nothing() {
  local call
  for call in help --help -h "--no-repo help"; do
    # shellcheck disable=SC2086  # the words of a call
    passes "$heel" $call
    has "  heel init "
  done
  for call in "web -h" "web $repo --review skim --help" "--no-repo --help" "--no-repo help name"; do
    # shellcheck disable=SC2086
    passes "$heel" $call
    has "heel <name> [dir]"
  done
  passes "$heel" init "$repo" --help
  has "heel init [dir]"
  nothing_opened
}

# What people may type out of habit, and what a flag was called before: they work, and are named nowhere.
other_names_work_but_the_help_doesnt_name_them() {
  local shown
  passes "$heel" help settings; shown=$out
  has "  --once "
  passes "$heel" help config; equals "$out" "$shown"
  passes "$heel" config --help; equals "$out" "$shown"
  passes "$heel" settings --once; shown=$out
  has "Settings of app"
  passes "$heel" config; equals "$out" "$shown"
  passes "$heel" config --once; equals "$out" "$shown"
  mistake 1 "--busy-at-once is how many" "heel help name" web --workers two
  mistake 1 "--busy-at-once is how many" "heel help name" web --busy-at-once two
  mistake 1 "--merge is you or coordinator" "heel help name" web --merge them
  out="$("$heel" help; "$heel" help init; "$heel" help name; cat "$root/README.md" "$root/docs/"*.md)"
  lacks "heel config"; lacks "--workers"; lacks "--merge me"
}

# mistake <status> <what it says> <where it points> <word>...
mistake() {
  local want=$1 says=$2 see=$3; shift 3
  exits "$want" "$heel" "$@"
  equals "$(wc -l <<<"$out" | tr -d ' ')" 1
  has "heel: "; has "$says"
  [[ $out == *"See: $see" ]] || fail "doesn't end with: See: $see" "output: $out"
  equals "$("$heel" "$@" 2>/dev/null)" ""
}

a_mistake_gets_one_line() {
  mkdir -p "$HOME/.config/heel"
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  mistake 2 "no command given" "heel help"
  mistake 2 "no command nonsense" "heel help" help nonsense
  mistake 2 "one command" "heel help" help init report
  mistake 2 "no flag --nonsense" "heel help name" web --nonsense
  mistake 2 "no flag --nonsense" "heel help init" init --nonsense
  mistake 2 "not also extra" "heel help init" init "$repo" extra
  mistake 2 "not also extra" "heel help name" web "$repo" extra
  mistake 2 "--review needs a value" "heel help init" init --review
  mistake 2 "name for the coordinator is missing" "heel help name" --no-repo
  mistake 1 "--review is none, skim or thorough" "heel help name" web --review deep
  mistake 1 "--general goes with init" "heel help name" web --general
  mistake 2 "doesn't know --nonsense" "heel help report" report --once --nonsense
  mistake 2 "don't go together: --once --chat" "heel help usage" usage --once --chat
  mistake 2 "doesn't know nonsense" "heel help layout" layout nonsense
  mistake 2 "one pane at most" "heel help layout" layout report usage
  mistake 2 "doesn't know --nonsense" "heel help resume" resume --nonsense
  mistake 2 "not also more" "heel help resume" resume web more
  mistake 1 "--fresh needs a name" "heel help resume" resume --fresh
  mistake 2 "doesn't know --nonsense" "heel help sidebar" sidebar --nonsense
  mistake 2 "doesn't know more" "heel help sidebar" sidebar --write more
  mistake 2 "doesn't know more" "heel help bar" bar more
  mistake 2 "settings takes no Review" "heel help settings" settings Review thorough
  mistake 2 "settings takes no Review" "heel help settings" config Review thorough
  exits 1 "$heel" settings --start; equals "$out" "heel: there is no terminal here to show the settings in"
  mistake 2 "doesn't know --nonsense" "heel help update" update --nonsense
  mistake 2 "not also more" "heel help update" update --main more
  mistake 2 "doesn't know more" "heel help --version" --version more
  nothing_opened
}

# A word that is no command is a coordinator's name. Where it can't be one, it was likely a typo.
an_unknown_word_that_cant_be_a_name_is_no_command() {
  mistake 1 "there is no command Report" "heel help" Report
  HERDR_ENV="" mistake 1 "there is no command reprot" "heel help" reprot
  nothing_opened
}

what_is_for_claude_says_so() {
  local word
  for word in kickoff cleanup yourself; do
    exits 1 "$heel" help "$word"
    has "type /heel $word"
  done
}

# in_a_terminal <command>...: runs it in one, for what depends on that.
in_a_terminal() { TERM=xterm python3 -I -c 'import os, pty, sys; sys.exit(os.waitstatus_to_exitcode(pty.spawn(sys.argv[1:])))' "$@" </dev/null; }

color_only_in_a_terminal_and_not_with_NO_COLOR() {
  local esc=$'\033'
  unset NO_COLOR
  passes "$heel" help; lacks "$esc"
  passes in_a_terminal "$heel" help; has "${esc}[1mStart${esc}[0m"; has "${esc}[36mheel init${esc}[0m  "
  passes in_a_terminal "$heel" help init; has "${esc}[36m--review${esc}[0m  "
  NO_COLOR=1 passes in_a_terminal "$heel" help; lacks "$esc"; has "  heel init  "
}

check help_works_for_each_command
check asking_for_help_starts_nothing
check other_names_work_but_the_help_doesnt_name_them
check a_mistake_gets_one_line
check an_unknown_word_that_cant_be_a_name_is_no_command
check what_is_for_claude_says_so
check color_only_in_a_terminal_and_not_with_NO_COLOR
finish
