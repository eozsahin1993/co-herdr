#!/usr/bin/env bash
# heel init and heel <name> as someone types them: in a real terminal, with the real git, what others ask there, and Ctrl-C. And
# what bin/heel hands over. All else that they do is in dashboard/src/init/tests/.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl

heel="$root/bin/heel"
# ready: Claude knows the project, GitHub the user, and the settings were looked at before.
ready() {
  mkdir -p "$HOME/.config/heel/projects"; echo role >"$HOME/.config/heel/coordinator.md"
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  jq -n --arg dir "$repo" '{hasCompletedOnboarding: true, projects: {($dir): {hasTrustDialogAccepted: true}}}' >"$HOME/.claude.json"
  git -C "$repo" remote set-url origin https://github.com/example/app.git
  echo "- Review: skim" >"$HOME/.config/heel/projects/app.md"
}
# typed [<text> <keys>]... -- <argument of heel>...: in a terminal.
typed() {
  local steps=()
  while [[ $1 != -- ]]; do steps+=("$1"); shift; done
  python3 -I "$root/tests/terminal.py" ${steps[@]+"${steps[@]}"} -- "$heel" "${@:2}"
}
nothing_started() { not_called " create "; not_called "agent start"; not_called "herdr server"; }
# branches: those that are there now, by the real git.
branches() { git -C "$repo" for-each-ref --format='%(refname:lstrip=2)' refs/heads | xargs; }

in_a_terminal_it_starts_both_and_shows_the_coordinator() {
  ready
  passes typed -- init
  has "✓ the coordinator"; has "✓ general, for questions that aren't tasks"
  lacks "Trust"; lacks "GitHub"; lacks "workspace wNew"; lacks "herdr opened"
  called "herdr agent start app-coord "; called "herdr agent start app-general "; called "herdr agent focus app-coord"
  equals "$(branches)" "app-coord app-general main"
}

outside_herdr_it_starts_it_and_becomes_it() {
  ready; touch "$FAKE/herdr-down"
  HERDR_ENV="" passes typed -- init
  called "herdr server"; has "herdr is running"
  has "To leave: ctrl+b, then q"; has "herdr opened"
}

# What Claude Code and gh ask, they ask themselves, in the same terminal.
others_ask_their_own_questions() {
  ready; echo '{"hasCompletedOnboarding": true}' >"$HOME/.claude.json"; touch "$FAKE/gh-logged-out"
  HERDR_ENV="" exits 1 typed "Trust this folder?" 'no\r' -- init
  has "nothing was started"; nothing_started
  passes typed "Trust this folder?" 'yes\r' -- init
  has "Claude Code asks whether you trust this folder"; has "This is GitHub's own login"
  called "claude /exit in $repo"; called "gh auth login --hostname github.com --web --git-protocol https"
  called "herdr agent start app-coord "
}

# slowly <command> <words>: with these it begins, and doesn't end by itself.
slowly() {
  mkdir -p "$T/slow"
  cat >"$T/slow/$1" <<END
#!/bin/sh
case "\$*" in "$2"*) : >"$T/began"; exec sleep 50 ;; esac
exec "$root/tests/fakes/$1" "\$@"
END
  chmod +x "$T/slow/$1"; export PATH="$T/slow:$PATH"
}
stopped="Stopped. Run the same command again, and it goes on from there."

ctrl_c_says_how_to_go_on() {
  ready; touch "$FAKE/gh-logged-out"
  # While another program has the terminal.
  slowly gh "auth login --hostname"
  exits 130 typed "\$ test -e '$T/began'" '\x03' -- init
  has "$stopped"; nothing_started
  # And while it waits for herdr. The same command goes on from there.
  rm -r "$T/slow" "$T/began" "$FAKE/gh-logged-out"
  slowly herdr "agent start app-coord"
  exits 130 typed "\$ test -e '$T/began'" '\x03' -- init
  has "$stopped"; not_called "agent start app-general"
  equals "$(branches)" "app-coord main"
}

first_time_in_a_project() { ready; rm "$HOME/.config/heel/projects/app.md"; }
what_is_changed_in_the_settings_counts() {
  first_time_in_a_project
  passes typed "how it will work here" '\x1b[B' "" '\x1b[C' "" '\r' -- init
  has "✓ the settings"
  equals "$(grep '^- ' "$HOME/.config/heel/projects/app.md")" "- Merge: me"
  called "herdr agent start app-coord "
}
leaving_the_settings_starts_nothing() {
  local key
  first_time_in_a_project
  for key in q '\x03'; do
    exits 1 typed "how it will work here" "$key" -- init; has "Nothing was started."; lacks "Stopped."
    nothing_started
  done
}
without_the_table_the_defaults_count() {
  first_time_in_a_project
  cp -R "$root/dashboard" "$T/dashboard"; rm -rf "$T/dashboard/bin" "$T/dashboard/target"
  rm "$HOME/.config/heel/dashboard"; ln -s "$T/dashboard" "$HOME/.config/heel/dashboard"
  HEEL_PANES_URL="file://$T/none" passes typed -- init
  has "can't be shown now, so what is set counts, or else the defaults"; called "herdr agent start app-coord "
}

without_a_terminal_nothing_is_asked() {
  ready; echo '{}' >"$HOME/.claude.json"; touch "$FAKE/gh-logged-out"
  passes "$heel" init "$repo"
  not_called "claude /exit"; not_called "gh auth"; not_called "agent focus"
  has "coordinator app (app-coord in herdr): workspace wNew"
}

by_name_it_writes_its_flags_down_and_starts_one() {
  ready
  passes "$heel" web "$repo" --merge coordinator --compact-at 150k
  has "coordinator web (web-coord in herdr): workspace wNew, pane pNew, branch web-coord from main, $FAKE/worktrees/web-coord, permissions auto, compacts at 150000 tokens"
  equals "$("$root/skills/heel-settings/settings.sh" --project app get Merge)" me
  equals "$(branches)" "main web-coord"
  # As a folder is typed.
  cd "$T" || exit 1
  passes "$heel" two code/../code/app; called "worktree create --cwd $repo --branch two-coord"
}

a_wrong_call_ends_with_2() {
  ready
  exits 2 "$heel" web --nonsense; has "heel: there is no flag --nonsense. See: heel help name"
  exits 2 "$heel" init "$repo" extra
  exits 1 "$heel" web "$T"; has "heel: $T is not a git repository"
  nothing_started
}

what_is_no_project_is_refused() {
  ready
  cd "$HOME" || exit 1
  exits 1 typed -- init; has "isn't a project, so nothing was started"
  git init -q "$T/new"; exits 1 "$heel" init "$T/new"; has "has no commit yet"
  nothing_started
}

# As when heel runs in a coordinator that compacts early, or the user's shell exports these.
a_size_in_the_callers_environment_is_not_passed_on() {
  ready
  export CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS=120000 CLAUDE_CODE_AUTO_COMPACT_WINDOW=120000
  passes "$heel" init "$repo"; called "agent start app-general "; not_called autoCompactWindow
  passes "$heel" web "$repo"; called "agent start web-coord "
  [[ ! -s $FAKE/compact-env ]] || fail "herdr was called with $(cat "$FAKE/compact-env")"
}

the_default_branch_of_a_local_repository_counts() {
  ready; git init -q "$T/trunk"; git -C "$T/trunk" symbolic-ref HEAD refs/heads/trunk; git -C "$T/trunk" commit -q --allow-empty -m first
  passes "$heel" init "$T/trunk"
  has "branch trunk-coord from trunk"
}

# As right after get.sh, in the same terminal window.
what_is_beside_heel_is_found_without_the_path() {
  ready; mkdir -p "$HOME/.local/bin"
  local tool
  for tool in herdr claude; do ln -s "$root/tests/fakes/$tool" "$HOME/.local/bin/$tool"; done
  mkdir "$T/fewer"
  for tool in gh curl; do ln -s "$root/tests/fakes/$tool" "$T/fewer/$tool"; done
  PATH="$T/fewer:${PATH#*"$root/tests/fakes:"}" passes "$heel" init "$repo"
  called "herdr agent start app-coord "
}

layout_takes_a_panes_name_and_needs_the_dashboard() {
  exits 2 "$heel" layout web
  exits 1 "$heel" layout
  has "run Heel's install.sh again"
  HERDR_ENV="" exits 1 "$heel" layout
  has "in a terminal inside herdr"
}

if [[ $# -gt 0 ]]; then for name in "$@"; do check "$name"; done; finish; fi
check in_a_terminal_it_starts_both_and_shows_the_coordinator
check outside_herdr_it_starts_it_and_becomes_it
check others_ask_their_own_questions
check ctrl_c_says_how_to_go_on
check what_is_changed_in_the_settings_counts
check leaving_the_settings_starts_nothing
check without_the_table_the_defaults_count
check without_a_terminal_nothing_is_asked
check by_name_it_writes_its_flags_down_and_starts_one
check a_wrong_call_ends_with_2
check what_is_no_project_is_refused
check a_size_in_the_callers_environment_is_not_passed_on
check the_default_branch_of_a_local_repository_counts
check what_is_beside_heel_is_found_without_the_path
check layout_takes_a_panes_name_and_needs_the_dashboard
finish
