#!/usr/bin/env bash
# heel open, as typed and as the key in herdr runs it, in a real terminal and with heel init. What it decides, in every case, is checked
# in dashboard/src/open/tests/, and what init and resume do themselves in test-coordinator.sh, test-init.sh and test-resume.sh.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl

heel="$root/bin/heel"
prepare() {
  mkdir -p "$HOME/.config/heel/projects" "$T/bin"; echo role >"$HOME/.config/heel/coordinator.md"
  printf '#!/bin/sh\n:\n' >"$T/bin/sleep"; chmod +x "$T/bin/sleep"; export PATH="$T/bin:$PATH"  # no waiting
  jq -n --arg dir "$repo" '{hasCompletedOnboarding: true, projects: {($dir): {hasTrustDialogAccepted: true}}}' >"$HOME/.claude.json"
  git -C "$repo" remote set-url origin https://github.com/example/app.git
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
}
# has_settings: of its own, so the table of the settings doesn't come first.
has_settings() { echo "- Review: skim" >"$HOME/.config/heel/projects/app.md"; }
# running <workspace> <folder>: a complete coordinator there. The test itself is the process.
running() {
  jq -nc --arg ws "$1" --arg cwd "$2" --argjson pid "$$" '{pane_id: ("p-" + $ws), workspace_id: $ws, cwd: $cwd, runs: "", agent: "claude",
    pid: $pid, argv: ["claude", "--remote-control", "x", "--append-system-prompt-file", "role"]}' >>"$FAKE/panes"
}
nothing_started() { not_called " create "; not_called "worktree open"; not_called "agent start"; }
# key <folder>: what herdr runs for the key, in the folder of the pane that has the focus.
key() {
  HERDR_PLUGIN_ID=heel HERDR_PLUGIN_ACTION_ID=open HERDR_PLUGIN_CONTEXT_JSON=$(jq -nc --arg dir "$1" '{focused_pane_cwd: $dir, workspace_cwd: "/"}') \
    python3 -I "$root/tests/terminal.py" --none -- "$heel" open
}
# window [<text> <keys>]...: what then runs in the small window.
window() { HERDR_PLUGIN_ID=heel HERDR_PLUGIN_ENTRYPOINT_ID=open python3 -I "$root/tests/terminal.py" "$@" -- "$heel" open; }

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
  rm "$HOME/.config/heel/dashboard"; ln -s "$T/dashboard" "$HOME/.config/heel/dashboard"
  export HEEL_PANES_URL="file://$T/none"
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
  passes "$heel" open; called "agent focus p-w1"
  exits 2 "$heel" open --nonsense; exits 2 "$heel" open one two
  exits 1 "$heel" open "$T/nowhere"; has "can't open the folder"
}

without_a_terminal_it_starts_nothing() {
  prepare
  exits 1 python3 -I "$root/tests/terminal.py" --none -- "$heel" open
  has "no coordinator of $repo runs"; nothing_started
}

# As after an update, whose program isn't there yet. Fetching it can take a while and go wrong, which nobody sees in the background.
without_the_program_the_window_says_why() {
  prepare; mkdir "$repo/src" "$T/clone"
  cp -R "$root/agents" "$root/bin" "$root/skills" "$root/dashboard" "$T/clone/"; rm -rf "$T/clone/dashboard/bin" "$T/clone/dashboard/target"
  export HEEL_PANES_URL="file://$T/none"; heel="$T/clone/bin/heel"
  passes key "$repo/src"; called "herdr plugin pane open --plugin heel --entrypoint open --cwd $repo/src"
  passes env HERDR_PLUGIN_ACTION_ID=open HERDR_PLUGIN_CONTEXT_JSON='{"focused' "$heel" open; lacks "jq:"
  called "herdr plugin pane open --plugin heel --entrypoint open --cwd $HOME"
  exits 1 window "it isn't published yet" "" "Press Enter to close this." '\r'
  exits 1 "$heel" open; lacks "Press Enter"
  nothing_started
}

check the_key_goes_to_a_running_one
check the_key_opens_the_window_if_none_runs
check the_first_time_the_settings_are_the_question
check nothing_starts_without_a_yes
check with_settings_the_window_asks_itself
check without_a_repository_only_a_yes_starts_one
check one_that_was_closed_comes_back_without_a_question
check what_goes_wrong_stays_until_its_read
check typed_in_a_pane_it_does_the_same
check without_a_terminal_it_starts_nothing
check without_the_program_the_window_says_why
finish
