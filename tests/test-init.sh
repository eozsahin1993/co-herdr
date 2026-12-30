#!/usr/bin/env bash
# heel init, as someone types it in a terminal: what it asks, and what it leaves to others to ask; and
# that it asks nothing where there is no terminal. The rest of what it starts is test-coordinator.sh's.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl

heel="$root/bin/heel"
# ready: Claude knows the project, and GitHub the user.
ready() {
  mkdir -p "$HOME/.config/heel/projects" "$T/bin"; echo role >"$HOME/.config/heel/coordinator.md"
  printf '#!/bin/sh\n:\n' >"$T/bin/sleep"; chmod +x "$T/bin/sleep"; export PATH="$T/bin:$PATH"  # no waiting
  jq -n --arg dir "$repo" '{hasCompletedOnboarding: true, projects: {($dir): {hasTrustDialogAccepted: true}}}' >"$HOME/.claude.json"
  git -C "$repo" remote set-url origin https://github.com/example/app.git
  seen
}
# Its settings were looked at before, as first_time_in_a_project says.
seen() { echo "- Review: skim" >"$HOME/.config/heel/projects/app.md"; }
new_folder() { echo '{"hasCompletedOnboarding": true}' >"$HOME/.claude.json"; }
# typed [<text> <keys>]... -- <argument of heel>...: in a terminal.
typed() {
  local steps=()
  while [[ $1 != -- ]]; do steps+=("$1"); shift; done
  python3 -I "$root/tests/terminal.py" ${steps[@]+"${steps[@]}"} -- "$heel" "${@:2}"
}
nothing_started() { not_called " create "; not_called "agent start"; not_called "herdr server"; }

# Not as if there was no coordinator yet.
if_the_program_breaks_off_nothing_starts() {
  local program
  ready; mkdir "$T/clone"
  cp -R "$root/agents" "$root/bin" "$root/skills" "$root/dashboard" "$T/clone/"; rm -rf "$T/clone/dashboard/target"
  program=$(bash -c "source '$T/clone/dashboard/binary.sh'; echo \"\$program\""); mv "$program" "$T/whole"
  cat >"$program" <<END
#!/bin/sh
[ "\$1" != bring-back ] || { echo "it broke off" >&2; exit 101; }
exec "$T/whole" "\$@"
END
  chmod +x "$program"
  exits 1 "$T/clone/bin/heel" init
  has "it broke off"; has "can't be told whether the project has a coordinator already (status 101), so no other was started"
  nothing_started
}

with_nothing_to_ask_it_asks_nothing() {
  ready
  passes typed -- init
  has "the coordinator"; has "general, for questions that aren't tasks"
  lacks "Trust"; lacks "GitHub"; lacks "workspace wNew"; lacks "herdr opened"
  not_called "claude /exit"; not_called "gh auth login"
  called "herdr agent start app-coord "; called "herdr agent start app-general "
  called "herdr agent focus app-coord"
}

outside_herdr_it_starts_it_and_opens_it() {
  ready; touch "$FAKE/herdr-down"
  HERDR_ENV="" passes typed -- init
  called "herdr server"; has "herdr is running"
  has "To leave: ctrl+b, then q"; has "herdr opened"
  # Without a terminal nobody is there to see it.
  mkdir "$T/desk"
  HERDR_ENV="" passes "$heel" init "$T/desk"; lacks "herdr opened"; has "open herdr in a terminal: herdr"
}

the_users_own_answers_are_asked_by_whose_they_are() {
  ready; new_folder
  passes typed "Trust this folder?" 'yes\r' -- init
  has "Claude Code asks whether you trust this folder"
  called "claude /exit in $repo"; not_called "claude auth login"
  called "herdr agent start app-coord "
}

a_no_starts_nothing() {
  ready; new_folder; local answer
  for answer in no esc; do
    HERDR_ENV="" exits 1 typed "Trust this folder?" "$answer\\r" -- init
    has "nothing was started"; nothing_started
  done
  # A folder that Claude has a note of, but no yes for.
  jq -n --arg dir "$repo" '{hasCompletedOnboarding: true, projects: {($dir): {hasTrustDialogAccepted: false, lastSessionId: "old"}}}' >"$HOME/.claude.json"
  HERDR_ENV="" exits 1 typed "Trust this folder?" 'esc\r' -- init
  has "nothing was started"; nothing_started
}

# Below a folder that the user trusts, it asks nothing, and notes no yes for this one.
where_claude_asks_nothing_it_goes_on() {
  ready; new_folder
  passes typed "Trust this folder?" 'trusted above\r' -- init
  called "herdr agent start app-coord "
}

a_missing_claude_login_is_asked_for() {
  ready; touch "$FAKE/logged-out"
  passes typed -- init
  has "You aren't logged in to Claude yet"; called "claude auth login"; not_called "claude /exit"
  # One that was never used asks for all of it itself.
  ready; : >"$FAKE/calls"; touch "$FAKE/logged-out"; mv "$HOME/.claude.json" "$T/old"
  mkdir "$T/desk"; cd "$T/desk" || exit 1
  passes typed "Trust this folder?" 'yes\r' -- init
  has "Claude Code is new here"; not_called "claude auth login"; called "claude /exit in $T/desk"
}

github_is_logged_in_to_the_way_the_project_does() {
  ready; touch "$FAKE/gh-logged-out"
  passes typed -- init --no-general
  has "This is GitHub's own login"; called "gh auth login --hostname github.com --web --git-protocol https"
  local url
  for url in git@github.com:example/app.git ssh://git@github.com/example/app.git git@github.com-work:example/app.git; do
    git -C "$repo" remote set-url origin "$url"; touch "$FAKE/gh-logged-out"; : >"$FAKE/calls"
    typed -- init --no-general >/dev/null 2>&1
    called "gh auth login --hostname github.com --web --git-protocol ssh --skip-ssh-key"
  done
}

without_github_it_goes_on_and_says_so() {
  ready; touch "$FAKE/gh-logged-out" "$FAKE/gh-declined"
  passes typed -- init; has "can't open pull requests until you run: gh auth login"; called "herdr agent start app-coord "
  git -C "$repo" remote set-url origin git@gitlab.com:example/app.git; : >"$FAKE/calls"
  typed -- init >/dev/null 2>&1; not_called "gh auth login"
  out=$(typed -- init 2>&1); has "The project is on gitlab.com"
  git -C "$repo" remote set-url origin "$T/origin.git"
  out=$(typed -- init 2>&1); has "isn't on GitHub yet"
}

first_time_in_a_project() { ready; rm "$HOME/.config/heel/projects/app.md"; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"; }
the_first_time_the_settings_are_shown() {
  first_time_in_a_project
  passes typed "how it will work here" '\r' -- init
  has "✓ the settings"; called "herdr agent start app-coord "
  [[ ! -e $HOME/.config/heel/projects/app.md ]] || fail "it wrote something: $(cat "$HOME/.config/heel/projects/app.md")"
}
what_is_changed_there_counts() {
  first_time_in_a_project
  passes typed "how it will work here" '\x1b[B' "" '\x1b[C' "" '\r' -- init
  equals "$(grep '^- ' "$HOME/.config/heel/projects/app.md")" "- Merge: me"
  called "herdr agent start app-coord "
}
leaving_the_settings_starts_nothing() {
  local key
  first_time_in_a_project
  for key in q '\x03'; do
    exits 1 typed "how it will work here" "$key" -- init; has "Nothing was started."
    not_called " create "; not_called "agent start"; not_called "server stop"
  done
  # A herdr that this has just started goes again.
  touch "$FAKE/herdr-down"
  HERDR_ENV="" exits 1 typed "how it will work here" q -- init; called "herdr server stop"; not_called " create "
}
without_the_table_the_defaults_count() {
  first_time_in_a_project
  cp -R "$root/dashboard" "$T/dashboard"; rm -rf "$T/dashboard/bin" "$T/dashboard/target"
  rm "$HOME/.config/heel/dashboard"; ln -s "$T/dashboard" "$HOME/.config/heel/dashboard"
  HEEL_PANES_URL="file://$T/none" passes typed -- init
  has "can't be shown now, so what is set counts, or else the defaults"; called "herdr agent start app-coord "
}
settings_in_the_command_are_answer_enough() {
  first_time_in_a_project
  passes typed -- init --review thorough; lacks "how it will work here"
}

without_a_terminal_nothing_is_asked() {
  ready; new_folder; touch "$FAKE/gh-logged-out"
  passes "$heel" init "$repo"
  not_called "claude /exit"; not_called "gh auth"
  has "coordinator app (app-coord in herdr): workspace wNew"; not_called "agent focus"
  touch "$FAKE/logged-out"; mkdir "$T/desk"; : >"$FAKE/calls"
  exits 1 "$heel" init "$T/desk"; has "isn't logged in, so nothing was started"
  not_called "claude auth login"
}

what_is_no_project_is_refused() {
  ready
  cd "$HOME" || exit 1
  exits 1 typed -- init; has "isn't a project, so nothing was started"; has "heel init ~/code/website"
  git init -q "$T/new"; exits 1 "$heel" init "$T/new"; has "has no commit yet"
  nothing_started
}

# running_one: a complete coordinator in w1. The test itself is its process.
running_one() {
  worktree app-coord; workspace w1 "$path" coordinator
  jq -nc --arg cwd "$path" --argjson pid "$$" '{pane_id: "p1", workspace_id: "w1", cwd: $cwd, runs: "", agent: "claude",
    pid: $pid, argv: ["claude", "--remote-control", "x", "--append-system-prompt-file", "role"]}' >>"$FAKE/panes"
  (cd "$path" && agent w1 app-coord idle)
}
# talked: it has a conversation on disk.
talked() {
  local project="$HOME/.claude/projects/${path//[^A-Za-z0-9]/-}"; mkdir -p "$project"
  jq -nc --arg cwd "$path" '{type: "custom-title", customTitle: "app"}, {type: "user", cwd: $cwd}' >"$project/c1.jsonl"
}

a_second_time_it_brings_you_back() {
  ready; running_one; talked; git -C "$repo" branch app-general
  HERDR_ENV="" passes typed -- init --review none
  has "the coordinator"; has "the settings in this command weren't used"; has "herdr opened"
  not_called " create "; not_called "agent start"; not_called "agent prompt"
  called "herdr agent focus app-coord"
}

one_that_was_stopped_halfway_is_finished() {
  ready; running_one
  passes typed -- init
  called "herdr agent prompt app-coord You have just been started"
  called "herdr agent start app-general "; not_called "agent start app-coord "
  # Only for someone who types it: /heel is about the coordinator.
  : >"$FAKE/calls"; git -C "$repo" worktree prune
  passes "$heel" init "$repo"; not_called "agent start"; has "already complete"
}

# With a conversation that isn't where it's looked for, as with a CLAUDE_CONFIG_DIR.
one_that_was_spoken_to_gets_no_second_first_message() {
  ready; running_one; git -C "$repo" branch app-general
  jq -c '.completion_seq = 7' "$FAKE/agents" >"$T/agents"; cat "$T/agents" >"$FAKE/agents"
  passes typed -- init; not_called "agent prompt"
}

a_general_session_without_its_claude_comes_back() {
  ready; running_one; talked
  worktree app-general; workspace w2 "$path" general
  jq -nc --arg cwd "$path" '{pane_id: "p2", workspace_id: "w2", cwd: $cwd, runs: ""}' >>"$FAKE/panes"
  passes typed -- init
  called "herdr agent start app-general --kind claude --pane p2"; not_called "pane close p2"; not_called " create "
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
  PATH="$T/bin:$T/fewer:${PATH#*"$root/tests/fakes:"}" passes "$heel" init "$repo"
  called "herdr agent start app-coord "
}

if [[ $# -gt 0 ]]; then for name in "$@"; do check "$name"; done; finish; fi
check with_nothing_to_ask_it_asks_nothing
check if_the_program_breaks_off_nothing_starts
check outside_herdr_it_starts_it_and_opens_it
check the_users_own_answers_are_asked_by_whose_they_are
check a_no_starts_nothing
check where_claude_asks_nothing_it_goes_on
check a_missing_claude_login_is_asked_for
check github_is_logged_in_to_the_way_the_project_does
check without_github_it_goes_on_and_says_so
check the_first_time_the_settings_are_shown
check what_is_changed_there_counts
check leaving_the_settings_starts_nothing
check without_the_table_the_defaults_count
check settings_in_the_command_are_answer_enough
check without_a_terminal_nothing_is_asked
check what_is_no_project_is_refused
check a_second_time_it_brings_you_back
check one_that_was_stopped_halfway_is_finished
check one_that_was_spoken_to_gets_no_second_first_message
check a_general_session_without_its_claude_comes_back
check the_default_branch_of_a_local_repository_counts
check what_is_beside_heel_is_found_without_the_path
finish
