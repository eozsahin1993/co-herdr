#!/usr/bin/env bash
# dashboard/open.sh, run again through `heel layout`
# shellcheck disable=SC2016  # the $names in single quotes are jq's

# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# coordinator_workspace: a coordinator in w1 with its panes, below a terminal that an earlier
# version opened.
coordinator_workspace() {
  mkdir -p "$HOME/.config/heel"
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  export HERDR_WORKSPACE_ID=w1
  worktree web-coord
  workspace w1 "$path" coordinator
  jq -nc '{workspace_id: "w1", pane_id: "claude", agent: "claude", name: "web-coord", agent_status: "idle"}' >>"$FAKE/agents"
  pane claude "" "claude --name web" 0 0 195 80
  pane t terminal "" 195 0 105 40
  pane r report "python3 -I dashboard.py report" 195 40 105 20
  pane u usage "python3 -I dashboard.py usage" 195 60 105 20
}
# pane <id> <name> <what runs in it, or nothing for a shell> <x> <y> <width> <height> [<tab>]
pane() {
  jq -nc --arg id "$1" --arg label "$2" --arg runs "$3" --argjson rect "{\"x\":$4,\"y\":$5,\"width\":$6,\"height\":$7}" --arg tab "${8:-w1:t1}" --arg cwd "$path" \
    '{pane_id: $id, workspace_id: "w1", tab_id: $tab, label: (if $label == "" then null else $label end), cwd: $cwd, runs: $runs, rect: $rect}' >>"$FAKE/panes"
}
# closed <id>...: the user closed these.
closed() { local id; for id in "$@"; do change --arg id "$id" 'select(.pane_id != $id)'; done; }
# now_runs <id> <what, or nothing>
now_runs() { change --arg id "$1" --arg runs "$2" 'if .pane_id == $id then .runs = $runs else . end'; }
change() { jq -c "$@" "$FAKE/panes" >"$T/panes"; mv "$T/panes" "$FAKE/panes"; }

layout() { : >"$FAKE/calls"; passes "$root/bin/heel" layout; }
only() { : >"$FAKE/calls"; passes "$root/bin/heel" layout "$1"; }
changes() { grep -E '^herdr pane (split|rename|run|swap|close|send|resize)|^herdr (agent|workspace|tab) [^l]' "$FAKE/calls"; }
unchanged() { equals "$(changes)" ""; }
# column: our panes from top to bottom, with what runs in them.
column() { jq -s -r 'map(select(.label)) | sort_by(.rect.y) | map(.label + (if .runs == "" then "" else "*" end)) | join(" ")' "$FAKE/panes"; }

nothing_missing_changes_nothing() {
  coordinator_workspace
  layout
  has "all panes are there"
  unchanged
}

each_closed_pane_comes_back_in_its_place() {
  coordinator_workspace
  local id
  for id in r u; do
    cp "$FAKE/panes" "$T/before"
    closed "$id"
    layout
    has "layout: opened "
    equals "$(column)" "terminal report* usage*"
    equals "$(grep -c '^herdr pane split' "$FAKE/calls")" 1
    [[ $(grep 'pane split' "$FAKE/calls") == *"--cwd $path --no-focus" ]] || fail "$(cat "$FAKE/calls")"
    layout
    unchanged
    mv "$T/before" "$FAKE/panes"
  done
}

heights() { jq -s -r 'map(select(.label)) | sort_by(.rect.y) | map(.rect.height) | join(" ")' "$FAKE/panes"; }
only_the_pane_that_makes_room_changes_its_size() {
  coordinator_workspace
  closed u
  layout
  equals "$(heights)" "40 14 6"
  closed r
  layout
  equals "$(heights)" "40 4 2"
}

no_terminal_is_opened() {
  coordinator_workspace
  closed t
  layout
  has "all panes are there"
  unchanged
  closed r u
  layout
  has "layout: opened report, usage"
  equals "$(column)" "report* usage*"
  exits 2 "$root/bin/heel" layout terminal
  equals "$(column)" "report* usage*"
}

several_closed_panes_come_back_too() {
  coordinator_workspace
  local ids
  for ids in r u "r u"; do
    cp "$FAKE/panes" "$T/before"
    # shellcheck disable=SC2086
    closed $ids
    layout
    equals "$(column)" "terminal report* usage*"
    mv "$T/before" "$FAKE/panes"
  done
}

after_a_herdr_restart_the_screens_start_again() {
  coordinator_workspace
  now_runs r ""; now_runs u ""
  layout
  has "started the report again, started the usage again"
  equals "$(changes)" "herdr pane run r ~/.local/bin/heel report
herdr pane run u ~/.local/bin/heel usage"
  layout
  unchanged
}

a_busy_pane_is_left_alone() {
  coordinator_workspace
  now_runs r "vim notes"; now_runs t "npm test"
  layout
  has "the report pane runs something else"
  unchanged
}

a_shell_in_another_folder_is_left_alone() {
  coordinator_workspace
  now_runs r ""
  change --arg cwd "$T" 'if .pane_id == "r" then .cwd = $cwd else . end'
  layout
  has "in another folder: left alone"
  unchanged
}

# left_alone <screen>...: with each of these in the report's pane, it is left alone.
left_alone() {
  local text
  for text in "$@"; do
    now_runs r ""; screen r "$text"$'\n\n'
    layout
    [[ $out == *"something may be typed in the report pane: left alone. If not, run there: heel report"* ]] || fail "started behind: $text"
    unchanged
  done
}

a_line_being_typed_is_left_alone() {
  coordinator_workspace
  left_alone 'me@mac web-coord % git sta' 'app ❯ ls' '➜  web-coord git sta' '➜  web-coord git:(main) ✗ ls' \
    '➜  web-coord git:(main) ls' 'me@mac web-coord % echo hi >' 'mac:web-coord me$ ls' 'me@box:~/web-coord$ ls' '[me@box web-coord]$ ls' 'odd prompt'
}

a_line_that_goes_on_is_left_alone() {
  coordinator_workspace
  local more
  for more in '>' 'dquote>' 'quote>' 'for>' 'cmdsubst>' 'heredoc>' 'for dquote>' '> me@mac web-coord %' 'dquote> web-coord'; do
    left_alone $'me@mac web-coord % rm -rf foo \\\n'"$more"
  done
  # Even where our own command came after the same before.
  left_alone $'> ~/.local/bin/heel report\nme@mac web-coord % rm -rf foo \\\n>'
}

a_long_line_that_wraps_is_left_alone() {
  coordinator_workspace
  left_alone $'me@mac web-coord % echo one two three\nfour $(date)' $'me@mac web-coord % rm -rf one two\n../web-coord' \
    $'me@mac web-coord % rm -rf one two\nweb-coord' $'me@mac web-coord % echo 100\n%'
}

text_that_ends_like_a_prompt_is_left_alone() {
  coordinator_workspace
  left_alone '➜  web-coord ls ../web-coord' '➜  web-coord echo $(date)' '➜  web-coord git:(main) echo $(date)' '➜  web-coord echo ✗' \
    'me@mac web-coord % ls ../web-coord' 'me@mac web-coord % echo %' 'me@box:~/web-coord$ echo $'
}

two_spaces_or_an_unknown_prompt_are_left_alone() {
  coordinator_workspace
  left_alone 'me@mac web-coord %  echo $(date)' 'me@mac web-coord %  [ -e x ]' 'me@mac web-coord %  cat >' \
    'odd: echo $(date)' 'odd: [ -e x ]' 'odd: cat >' 'odd: ls web-coord' '❯' '%' '$' 'me@mac other %' '➜  other' ''
}

a_pane_that_is_scrolled_up_is_left_alone() {
  coordinator_workspace
  change 'if .pane_id == "r" then .scrolled = 3 else . end'
  left_alone 'me@mac web-coord %'
  change 'del(.scrolled)'
  layout; has "started the report again"
}

a_usual_empty_prompt_starts_it_again() {
  coordinator_workspace
  local line
  for line in 'me@mac web-coord %' 'mac:web-coord me$' "me@box:$path\$" '[me@box web-coord]$' \
    '➜  web-coord' '➜  web-coord git:(main)' '➜  web-coord git:(fix/a-b) ✗'; do
    now_runs r ""; screen r $'me@mac web-coord % heel report\n'"$line"$' \n\n'
    layout
    [[ $out == *"started the report again"* ]] || fail "not started at: $line"
  done
  # A folder in the home, as bash shows it.
  HOME=${path%/*}; export HOME
  mkdir -p "$HOME/.claude"; mkdir -p "$HOME/.config"; ln -s "$T/home/.config/heel" "$HOME/.config/heel"
  now_runs r ""; screen r 'me@box:~/web-coord$ '
  layout; has "started the report again"
}

# heel resume passes on how an empty prompt looks here, as it has just learned it. Nothing is typed or sent behind anything else.
with_any_prompt_only_an_empty_one_starts_it_again() {
  coordinator_workspace
  export HEEL_EMPTY_PROMPT=$'❯\n-- INSERT --'
  left_alone $'❯ git commit -m "half a\n-- INSERT --' $'web on main\n❯ ls\n-- INSERT --' '❯' $'❯\n-- NORMAL --' 'odd prompt'
  now_runs r ""; screen r $'❯ make\ndone\nweb on main took 2h\n❯ \n-- INSERT --\n\n'
  layout; has "started the report again"
  equals "$(changes)" "herdr pane run r ~/.local/bin/heel report"
}

# As from another coordinator: herdr's workspace is that of who runs it, and its panes are all there.
in_another_coordinators_folder_it_is_about_that_one() {
  coordinator_workspace
  now_runs r ""
  local other
  worktree other-coord; other=$path
  workspace w2 "$other" coordinator
  jq -nc '{workspace_id: "w2", pane_id: "c2", agent: "claude", name: "other-coord", agent_status: "idle"}' >>"$FAKE/agents"
  local name
  for name in report usage; do
    jq -nc --arg name "$name" --arg cwd "$other" '{pane_id: "\($name)2", workspace_id: "w2", tab_id: "w2:t1", label: $name, cwd: $cwd,
      runs: "bash /u/.local/bin/heel \($name)", rect: {x: 0, y: 0, width: 9, height: 9}}' >>"$FAKE/panes"
  done
  export HERDR_WORKSPACE_ID=w2
  cd "$other" || exit 1
  layout; has "layout: all panes are there"; lacks "for the coordinator in"; unchanged
  cd "$T/worktrees/web-coord" || exit 1
  layout
  has "layout: for the coordinator in $T/worktrees/web-coord (herdr workspace w1)"
  has "started the report again"
  equals "$(changes)" "herdr pane run r ~/.local/bin/heel report"
}

the_users_own_panes_are_left_alone() {
  coordinator_workspace
  pane mine "" "" 100 0 95 80
  pane named "logs" "" 0 0 300 80 w1:t2
  layout
  unchanged
  closed u
  layout
  equals "$(grep -c '^herdr pane split' "$FAKE/calls")" 1
  called "pane split r --direction down"
  not_called "pane run mine"; not_called "pane run named"; not_called "pane run t "
}

without_a_clear_place_nothing_opens() {
  coordinator_workspace
  cp "$FAKE/panes" "$T/before"
  # All of ours closed, and a pane of the user's beside Claude.
  closed t r u; pane mine "" "" 195 0 105 80
  layout; has "other panes are where it goes"; unchanged
  # The usage moved to another tab.
  cp "$T/before" "$FAKE/panes"; closed r u; pane u usage "python3 -I dashboard.py usage" 0 0 300 80 w1:t2
  layout; has "in different tabs"; unchanged
  # The usage moved above the terminal.
  cp "$T/before" "$FAKE/panes"; closed r u; pane u usage "python3 -I dashboard.py usage" 195 -20 105 20
  layout; has "the panes were moved"; unchanged
  # The report moved to the left of Claude.
  cp "$T/before" "$FAKE/panes"; closed r u; pane r report "python3 -I dashboard.py report" -50 40 50 20
  layout; has "the panes were moved"; unchanged
  cp "$T/before" "$FAKE/panes"; closed u; touch "$FAKE/zoomed"
  layout; has "a pane is zoomed"; unchanged
}

two_panes_of_one_name_are_pointed_out() {
  coordinator_workspace
  closed t; pane r2 report "" 0 0 10 10
  layout
  has "more than one pane is named report"
  unchanged
}

a_pane_it_cannot_name_is_closed_again() {
  coordinator_workspace
  closed u
  touch "$FAKE/rename-fails"
  exits 1 "$root/bin/heel" layout
  has "couldn't name the usage pane"
  equals "$(column)" "terminal report*"
  equals "$(wc -l <"$FAKE/panes" | tr -d ' ')" 3
}

without_a_repository_the_screens_know_it() {
  coordinator_workspace
  jq -nc '{workspace_id: "w1", label: "desk-coord"}' >"$FAKE/workspaces"
  closed u; now_runs r ""
  layout
  called "pane run r ~/.local/bin/heel report --no-repo"
  called "heel usage --no-repo"
}

only_in_a_coordinators_workspace() {
  coordinator_workspace
  workspace w2 "$path" feat-x; agent w2 feat-x idle
  HERDR_WORKSPACE_ID=w2 exits 1 "$root/bin/heel" layout
  has "isn't a coordinator's workspace"
  unchanged
}

two_at_once_open_nothing_twice() {
  coordinator_workspace
  closed u
  mkdir -p "$HOME/.config/heel/state/layout-w1.lock"
  layout; has "already at work"; unchanged
  touch -t 202001010000 "$HOME/.config/heel/state/layout-w1.lock"
  layout; has "opened usage"
  [[ ! -e $HOME/.config/heel/state/layout-w1.lock ]] || fail "it left its lock"
}

one_pane_by_name_leaves_the_others_closed() {
  coordinator_workspace
  closed t u
  only report
  has "layout: the report pane is there"; unchanged
  closed r
  local name
  # Each on its own first, right beside Claude.
  for name in report usage; do
    cp "$FAKE/panes" "$T/before"
    only "$name"
    has "layout: opened $name"
    equals "$(column)" "$name*"
    [[ $(grep 'pane split' "$FAKE/calls") == *"split claude --direction right"*"--no-focus" ]] || fail "$(cat "$FAKE/calls")"
    mv "$T/before" "$FAKE/panes"
  done
  # And in its place among the others, in whatever order they come.
  only usage; only report
  equals "$(column)" "report* usage*"
  exits 2 "$root/bin/heel" layout nonsense
}

# herdr_focuses: herdr's socket. It keeps the pane of each request in $FAKE/focus.
herdr_focuses() {
  export HERDR_SOCKET_PATH="$T/s"
  python3 -I - "$T/s" "$FAKE/focus" <<'PY' &
import json, socket, sys
server = socket.socket(socket.AF_UNIX)
server.bind(sys.argv[1])
server.listen(5)
while True:
    asked, _ = server.accept()
    with asked, asked.makefile('rwb') as lines, open(sys.argv[2], 'a') as told:
        ask = json.loads(lines.readline())
        print(ask['method'], ask['params']['pane_id'], file=told, flush=True)
        lines.write(b'{}\n')
PY
  socket_pid=$!
  disown  # no word of its end
  # shellcheck disable=SC2064  # as it is now
  trap "kill $socket_pid; rm -rf '$T'" EXIT
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do [[ ! -S $T/s ]] || return 0; sleep 0.1; done
  fail "no socket"
}

# A real swap in herdr focuses the pane, and goes to its workspace.
the_focus_goes_back_after_a_swap() {
  coordinator_workspace; herdr_focuses
  closed r
  change 'if .pane_id == "claude" then .focused = true else . end'
  only report
  has "layout: opened report"
  equals "$(cat "$FAKE/focus")" "pane.focus claude"
  # The user is in another workspace: the coordinator's tab gets its own back first.
  closed "$(jq -r 'select(.label == "report").pane_id' "$FAKE/panes")"
  rm "$FAKE/focus"
  change '.focused = (.pane_id == "u")'
  jq -nc '{pane_id: "far", workspace_id: "w9", tab_id: "w9:t1", label: null, cwd: "/", runs: "", focused: true}' >>"$FAKE/panes"
  only report
  equals "$(cat "$FAKE/focus")" "pane.focus u
pane.focus far"
}

the_screens_are_known_however_they_run() {
  coordinator_workspace
  now_runs r "bash /u/.local/bin/heel report"; now_runs u "bash /x/dashboard/pane.sh usage"
  layout
  unchanged
  now_runs r "$program report"; now_runs u "$program usage --no-repo"
  layout
  unchanged
  # Open since before the program was called heel.
  now_runs r "/x/dashboard/bin/heel-panes-0123456789ab report"; now_runs u "/x/dashboard/bin/heel-panes-0123456789ab usage"
  layout
  unchanged
}

# As in a clone of a repo called my-coord: its own workspace is labeled like a coordinator's.
a_main_checkout_named_coord_is_no_coordinators() {
  coordinator_workspace
  jq -nc '{workspace_id: "w1", label: "my-coord", worktree: {is_linked_worktree: false, checkout_path: "/x/my-coord"}}' >"$FAKE/workspaces"
  jq -nc '{workspace_id: "w1", pane_id: "claude", agent: "claude", agent_status: "idle"}' >"$FAKE/agents"
  closed r
  exits 1 "$root/bin/heel" layout
  has "isn't a coordinator's workspace"
  unchanged
}

check nothing_missing_changes_nothing
check each_closed_pane_comes_back_in_its_place
check only_the_pane_that_makes_room_changes_its_size
check no_terminal_is_opened
check several_closed_panes_come_back_too
check after_a_herdr_restart_the_screens_start_again
check a_busy_pane_is_left_alone
check a_shell_in_another_folder_is_left_alone
check a_line_being_typed_is_left_alone
check a_line_that_goes_on_is_left_alone
check a_long_line_that_wraps_is_left_alone
check text_that_ends_like_a_prompt_is_left_alone
check two_spaces_or_an_unknown_prompt_are_left_alone
check a_pane_that_is_scrolled_up_is_left_alone
check a_usual_empty_prompt_starts_it_again
check with_any_prompt_only_an_empty_one_starts_it_again
check in_another_coordinators_folder_it_is_about_that_one
check the_users_own_panes_are_left_alone
check without_a_clear_place_nothing_opens
check two_panes_of_one_name_are_pointed_out
check a_pane_it_cannot_name_is_closed_again
check without_a_repository_the_screens_know_it
check only_in_a_coordinators_workspace
check two_at_once_open_nothing_twice
check one_pane_by_name_leaves_the_others_closed
check the_screens_are_known_however_they_run
check a_main_checkout_named_coord_is_no_coordinators
check the_focus_goes_back_after_a_swap
finish
