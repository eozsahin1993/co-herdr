#!/usr/bin/env bash
# coh open, as typed and as the key in herdr runs it. What init and resume do themselves is checked in
# test-coordinator.sh, test-init.sh and test-resume.sh.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl

coh="$root/bin/coh"
prepare() {
  mkdir -p "$HOME/.claude/co-herdr/projects" "$T/bin"; echo role >"$HOME/.claude/co-herdr/coordinator.md"
  printf '#!/bin/sh\n:\n' >"$T/bin/sleep"; chmod +x "$T/bin/sleep"; export PATH="$T/bin:$PATH"  # no waiting
  jq -n --arg dir "$repo" '{hasCompletedOnboarding: true, projects: {($dir): {hasTrustDialogAccepted: true}}}' >"$HOME/.claude.json"
  git -C "$repo" remote set-url origin https://github.com/example/app.git
  ln -s "$root/dashboard" "$HOME/.claude/co-herdr/dashboard"
}
# has_settings: of its own, so the table of the settings doesn't come first.
has_settings() { echo "- Review: skim" >"$HOME/.claude/co-herdr/projects/app.md"; }
# running <workspace> <folder>: a complete coordinator there. The test itself is the process.
running() {
  jq -nc --arg ws "$1" --arg cwd "$2" --argjson pid "$$" '{pane_id: ("p-" + $ws), workspace_id: $ws, cwd: $cwd, runs: "", agent: "claude",
    pid: $pid, argv: ["claude", "--remote-control", "x", "--append-system-prompt-file", "role"]}' >>"$FAKE/panes"
}
nothing_started() { not_called " create "; not_called "worktree open"; not_called "agent start"; }
# key <folder>: what herdr runs for the key, in the folder of the pane that has the focus.
key() {
  HERDR_PLUGIN_ID=heel HERDR_PLUGIN_ACTION_ID=open HERDR_PLUGIN_CONTEXT_JSON=$(jq -nc --arg dir "$1" '{focused_pane_cwd: $dir, workspace_cwd: "/"}') \
    python3 -I "$root/tests/terminal.py" --none -- "$coh" open
}
# window [<text> <keys>]...: what then runs in the small window.
window() { HERDR_PLUGIN_ID=heel HERDR_PLUGIN_ENTRYPOINT_ID=open python3 -I "$root/tests/terminal.py" "$@" -- "$coh" open; }

the_key_goes_to_a_running_one() {
  prepare; worktree app-coord; workspace w1 "$path" coordinator; running w1 "$path"
  worktree feat/x  # from a topic of the same project
  passes key "$path"
  called "agent focus p-w1"; not_called "plugin pane"; nothing_started
}

the_key_opens_the_window_if_none_runs() {
  prepare; mkdir "$repo/src"
  passes key "$repo/src"
  called "herdr plugin pane open --plugin heel --entrypoint open --cwd $repo"
  nothing_started
}

another_projects_doesnt_count() {
  prepare; workspace w1 "$T/other" other-coord; running w1 "$T/other"
  passes key "$repo"
  not_called "agent focus"; called "plugin pane open"
}

the_first_time_the_settings_are_the_question() {
  prepare
  passes window "how it will work here" q; lacks "Press Enter to close"; lacks "Start one?"; nothing_started
  passes window "how it will work here" '\r'; lacks "Start one?"
  called "agent start app-coord "; called "agent start app-general "
}

# Not even where the table can't be shown.
nothing_starts_without_a_yes() {
  prepare
  cp -R "$root/dashboard" "$T/dashboard"; rm -rf "$T/dashboard/bin" "$T/dashboard/target"
  rm "$HOME/.claude/co-herdr/dashboard"; ln -s "$T/dashboard" "$HOME/.claude/co-herdr/dashboard"
  export COH_PANES_URL="file://$T/none"
  passes window "Start one? [Y/n]" 'n\r'; has "can't be shown now"; has "Nothing was started."; nothing_started
}

with_settings_the_window_asks_itself() {
  prepare; has_settings
  passes window "There is no coordinator for app yet" "" "Start one? [Y/n]" 'n\r'; has "Nothing was started."; nothing_started
  passes window "Start one? [Y/n]" '\r'
  called "agent start app-coord "; called "agent start app-general "
}

without_a_repository_only_a_yes_starts_one() {
  prepare; mkdir "$T/plain"; cd "$T/plain" || exit 1
  passes window "has no repository" "" "[y/N]" '\r'; has "Nothing was started."; nothing_started
}

one_that_was_closed_comes_back_without_a_question() {
  prepare; worktree app-coord
  passes window
  called "worktree open --cwd $repo --branch app-coord"; called "agent start app-coord "
  lacks "Start one?"; not_called " create "
}

what_goes_wrong_stays_until_its_read() {
  prepare; worktree app-coord; worktree web-coord
  exits 1 window "more than one coordinator" "" "Press Enter to close this." '\r'
  nothing_started
}

typed_in_a_pane_it_does_the_same() {
  prepare; worktree app-coord; workspace w1 "$path" coordinator; running w1 "$path"
  passes "$coh" open; called "agent focus p-w1"
  exits 2 "$coh" open --nonsense; exits 2 "$coh" open one two
  exits 1 "$coh" open "$T/nowhere"; has "can't open the folder"
}

without_a_terminal_it_starts_nothing() {
  prepare
  exits 1 python3 -I "$root/tests/terminal.py" --none -- "$coh" open
  has "no coordinator of $repo runs"; nothing_started
}

check the_key_goes_to_a_running_one
check the_key_opens_the_window_if_none_runs
check another_projects_doesnt_count
check the_first_time_the_settings_are_the_question
check nothing_starts_without_a_yes
check with_settings_the_window_asks_itself
check without_a_repository_only_a_yes_starts_one
check one_that_was_closed_comes_back_without_a_question
check what_goes_wrong_stays_until_its_read
check typed_in_a_pane_it_does_the_same
check without_a_terminal_it_starts_nothing
finish
