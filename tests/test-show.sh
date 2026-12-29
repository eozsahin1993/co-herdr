#!/usr/bin/env bash
# `heel report` and `heel usage`, live and with --chat, and /heel report on top.
# shellcheck disable=SC2016  # the $names in single quotes are jq's
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/screen.sh
source "$(dirname "$0")/screen.sh"

coordinator="$root/bin/heel" start="$root/skills/heel/start.sh"
settings() { "$root/skills/heel-settings/settings.sh" --project "${project:-app}" "$@" >/dev/null; }
installed() { mkdir -p "$HOME/.config/heel"; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"; }
# a_pane <id> <name> <what runs in it> <x> <y> <width> <height>
a_pane() {
  jq -nc --arg id "$1" --arg label "$2" --arg runs "$3" --argjson rect "{\"x\":$4,\"y\":$5,\"width\":$6,\"height\":$7}" --arg cwd "$place" \
    '{pane_id: $id, workspace_id: "w1", tab_id: "w1:t1", label: (if $label == "" then null else $label end), cwd: $cwd, runs: $runs, rect: $rect}' >>"$FAKE/panes"
}
# a_coordinator <folder>: one in w1 with its dashboard, whose session this is.
a_coordinator() {
  installed
  place=$1
  export HERDR_WORKSPACE_ID=w1
  jq -nc '{workspace_id: "w1", tab_id: "w1:t1", pane_id: "claude", agent: "claude", name: "web-coord", agent_status: "working"}' >>"$FAKE/agents"
  a_pane claude "" claude 0 0 195 80
  a_pane t terminal "" 195 0 105 40
  a_pane r report "python3 -I dashboard.py report" 195 40 105 20
  a_pane u usage "python3 -I dashboard.py usage" 195 60 105 20
}
in_a_worktree() { worktree web-coord; workspace w1 "$path" coordinator; a_coordinator "$path"; }
in_place() { jq -nc '{workspace_id: "w1", label: "desk-coord"}' >>"$FAKE/workspaces"; a_coordinator "$1"; }
closed() { jq -c --arg id "$1" 'select(.pane_id != $id)' "$FAKE/panes" >"$T/panes"; mv "$T/panes" "$FAKE/panes"; }
changes() { grep -E '^herdr pane (split|rename|run|swap|close|send|resize|focus)|^herdr (agent|workspace|tab) [^l]' "$FAKE/calls"; }

# topic <workspace> <branch> <status>
topic() {
  worktree "$2"; workspace "$1" "$path" "${2//\//-}"
  jq -nc --arg ws "$1" '{workspace_id: $ws, tab_id: "\($ws):t1", number: 1}' >>"$FAKE/tabs"
  jq -nc --arg ws "$1" --arg name "${2//\//-}" --arg status "$3" \
    '{workspace_id: $ws, tab_id: "\($ws):t1", pane_id: "\($ws):p1", name: $name, agent_status: $status}' >>"$FAKE/agents"
}
# github <open|merged> <branch> <number> <title> [<more fields>]
github() {
  local more=${5:-}
  jq -nc --arg state "$1" --arg branch "$2" --argjson number "$3" --arg title "$4" --argjson more "${more:-"{}"}" \
    '{state: $state, branch: $branch, headRefName: $branch, number: $number, title: $title} + $more' >>"$FAKE/pulls"
}
some_work() {
  topic w2 feat/a working; topic w3 fix/b blocked; topic w4 feat/c "done"; topic w5 feat/d "done"
  github open feat/c 7 c '{"statusCheckRollup":[{"conclusion":"SUCCESS"}]}'; passed feat/c
  github open feat/d 8 d '{"statusCheckRollup":[{"conclusion":"FAILURE"}]}'
  github merged feat/old 6 "feat: old"
}

with_the_pane_open_nothing_moves() {
  in_a_worktree; some_work
  passes "$start" report
  in_order "layout: the report pane is there" "**app** · 4 open · 1 needs you" "**fix-b**: needs you"
  equals "$(changes)" ""
}

a_closed_pane_comes_back_alone_and_unfocused() {
  in_a_worktree; closed r; closed t
  passes "$start" report
  in_order "layout: opened report" "**app** · 0 open" "Nothing open."
  equals "$(grep -c '^herdr pane split' "$FAKE/calls")" 1
  [[ $(grep '^herdr pane split' "$FAKE/calls") == *" --no-focus" ]] || fail "$(cat "$FAKE/calls")"
  called "/.local/bin/heel report"
  equals "$(jq -s -r 'map(select(.label)) | sort_by(.rect.y) | map(.label) | join(" ")' "$FAKE/panes")" "report usage"
  : >"$FAKE/calls"
  passes "$start" report
  equals "$(changes)" ""
}

the_list_says_what_the_pane_shows() {
  in_a_worktree; some_work
  settings next add 'Dark mode?'
  settings next add 'After merge: git pull and run ./install.sh (#6)'
  passes "$coordinator" report --chat
  equals "$(sed 1,2d <<<"$out")" "**app** · 4 open · 1 needs you

- **fix-b**: needs you · no pull request yet
- **feat-c**: your review · #7 CI passed, reviewed
- **feat-a**: working · no pull request yet
- **feat-d**: CI failed · #8

**Merged**
- #6 feat: old

**For you, after a merge**
- git pull and run ./install.sh (#6)

**Next up**
- Dark mode?"
  COLUMNS=113 LINES=30 passes "$coordinator" report --once
  in_order "4 open" fix-b "needs you" feat-c "your review" "#7" feat-a working feat-d "CI failed" "#8" merged "#6" "feat: old"
}

what_cant_be_read_is_said() {
  in_a_worktree; topic w2 feat/a working
  touch "$FAKE/gh-down"; git remote set-url origin https://github.com/example/app.git
  passes "$coordinator" report --chat
  in_order "gh can't read GitHub" "**feat-a**: working · pull request unknown"
  lacks "no pull request yet"
}

usage_goes_the_same_way() {
  in_a_worktree; closed u
  passes "$start" usage
  in_order "layout: opened usage" "**Claude limits**" "**Tokens today**"
}

other_arguments_start_nothing() {
  in_a_worktree; closed r
  exits 1 "$start" reports
  has "/heel report"
  exits 1 "$start" report usage
  exits 1 "$start" terminal
  lacks "/heel terminal"
  exits 2 "$coordinator" report --chat --once
  exits 2 "$coordinator" report nonsense
  equals "$(changes)" ""
}

in_another_session_there_is_only_the_list() {
  in_a_worktree; closed r; some_work
  cd "$T/worktrees/feat-a" || exit 1
  HERDR_WORKSPACE_ID=w2 passes "$start" report
  in_order "no pane opened" "4 open" fix-b
  HERDR_ENV="" HERDR_WORKSPACE_ID="" passes "$start" usage
  has "**Claude limits**"
  equals "$(changes)" ""
}

without_a_repository_it_lists_the_agents_beside_it() {
  mkdir "$T/desk"; in_place "$T/desk"
  agent w1 trip-ideas blocked
  project=desk settings next add 'Book it'
  cd / || exit 1
  passes "$start" report
  in_order "**desk** · 1 open · 1 needs you" "- **trip-ideas**: needs you" "**Next up**" "Book it"
  lacks "pull request"; not_called "gh "
  cd "$T/desk" || exit 1
  COLUMNS=113 LINES=30 passes "$coordinator" report --once
  has trip-ideas
  # In a folder without one, away from the coordinator, there's nothing to report on.
  HERDR_WORKSPACE_ID="" exits 1 "$start" report
  has "No report here"
  HERDR_WORKSPACE_ID="" passes "$start" usage
}

a_folder_whose_git_is_a_backup_counts_as_none() {
  in_place "$repo"
  agent w1 trip-ideas idle
  passes "$coordinator" report --chat
  has trip-ideas; not_called "gh "
}

in_any_terminal_it_runs_live() {
  installed; topic w2 feat/a working
  pane=$coordinator passes live report
  [[ $out == $'\033[?1049h'*feat-a* ]] || fail "$out"
  equals "$(changes)" ""
}

in_a_folder_without_a_repository_the_workspaces_coordinator_counts() {
  in_a_worktree; topic w2 feat/a working
  mkdir "$T/plain"; cd "$T/plain" || exit 1
  COLUMNS=113 LINES=30 passes "$coordinator" report --once
  in_order "app " "1 open" "work    PR" feat-a working
  # Another project's folder is about that project.
  git init -q "$T/code/other"; cd "$T/code/other" || exit 1
  COLUMNS=113 LINES=30 passes "$coordinator" report --once
  in_order "other " "0 open"
  lacks feat-a
}

without_one_either_its_own_folder_counts() {
  mkdir "$T/desk" "$T/plain"; in_place "$T/desk"
  agent w1 trip-ideas blocked
  cd "$T/plain" || exit 1
  COLUMNS=113 LINES=30 passes "$coordinator" report --once
  in_order "desk " "1 open" trip-ideas
}

a_coordinator_is_never_named_terminal() {
  in_a_worktree
  exits 1 "$coordinator" terminal
  has "there is no terminal pane any more"
  lacks "heel layout"
  exits 1 "$coordinator" terminal "$repo"
  equals "$(changes)" ""
  not_called " create "
}

what_is_typed_in_claude_starts_nothing_here() {
  in_a_worktree
  exits 1 "$coordinator" kickoff "$repo"; has "type /heel kickoff <topic> in Claude"
  equals "$(changes)" ""
  not_called " create "
}

# In Claude it opens the table below the chat, and prints them as a list for it.
settings_open_below_the_chat_until_the_user_is_done() {
  local word
  in_a_worktree
  settings set Review thorough
  passes "$start" settings
  in_order "layout: opened settings" "| Setting | Value | From |" "| Review | thorough: a full code review | **this project**"
  equals "$(changes | grep -v rename)" "herdr pane split claude --direction down --ratio 0.55 --cwd $path --no-focus
herdr pane run p1 exec ~/.local/bin/heel settings --here"
  equals "$(jq -r 'select(.label == "settings") | "\(.rect.x) \(.rect.width) \(.rect.height)"' "$FAKE/panes")" "0 195 36"
  : >"$FAKE/calls"
  for word in settings config; do
    passes "$start" "$word"
    in_order "layout: the settings pane is there" "| Review |"
  done
  passes "$coordinator" layout
  lacks settings
  equals "$(changes)" ""
  # Once it's over, its pane is gone, or a shell is left there.
  jq -c 'if .label == "settings" then .runs = "" else . end' "$FAKE/panes" >"$T/panes"; mv "$T/panes" "$FAKE/panes"
  passes "$start" settings
  has "layout: started the settings again"
  equals "$(changes)" "herdr pane run p1 exec ~/.local/bin/heel settings --here"
}

settings_that_cant_open_are_still_listed() {
  in_a_worktree
  touch "$FAKE/zoomed"
  passes "$start" settings
  in_order "layout: no pane opened, as a pane is zoomed" "| Review |"
  rm "$FAKE/zoomed"
  topic w2 feat/a working
  cd "$T/worktrees/feat-a" || exit 1
  HERDR_WORKSPACE_ID=w2 passes "$start" settings
  in_order "layout: no pane opened, as this isn't a coordinator's session" "| Review |"
  HERDR_ENV="" HERDR_WORKSPACE_ID="" passes "$start" settings
  has "| Review |"
  equals "$(changes)" ""
}

every_ready_made_pane_can_be_asked_for() {
  local name
  # shellcheck source=dashboard/workspace.sh
  source "$root/dashboard/workspace.sh"
  for name in $tiles settings; do
    grep -qF "start.sh\" $name)" "$root/skills/heel/SKILL.md" || fail "the skill may not run $name"
  done
}

check with_the_pane_open_nothing_moves
check settings_open_below_the_chat_until_the_user_is_done
check settings_that_cant_open_are_still_listed
check a_closed_pane_comes_back_alone_and_unfocused
check the_list_says_what_the_pane_shows
check what_cant_be_read_is_said
check usage_goes_the_same_way
check other_arguments_start_nothing
check in_another_session_there_is_only_the_list
check without_a_repository_it_lists_the_agents_beside_it
check a_folder_whose_git_is_a_backup_counts_as_none
check in_any_terminal_it_runs_live
check in_a_folder_without_a_repository_the_workspaces_coordinator_counts
check without_one_either_its_own_folder_counts
check a_coordinator_is_never_named_terminal
check what_is_typed_in_claude_starts_nothing_here
check every_ready_made_pane_can_be_asked_for
finish
