#!/usr/bin/env bash
# dashboard/pane.sh report, with the real git, the real processes and in a real terminal. What each row says, and what changes
# as time passes, are Rust tests in dashboard/src/report/tests/report.rs.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/screen.sh
source "$(dirname "$0")/screen.sh"

# report <columns> <rows> [<flag>]: one frame, without colors.
report() { COLUMNS=$1 LINES=$2 passes "$pane" report --once ${3:+"$3"}; }

# github <open|merged> <branch> <number> <title> [<more fields>]
github() {
  local more=${5:-}
  jq -nc --arg state "$1" --arg branch "$2" --argjson number "$3" --arg title "$4" --argjson more "${more:-"{}"}" \
    '{state: $state, branch: $branch, headRefName: $branch, number: $number, title: $title} + $more' >>"$FAKE/pulls"
}
checks() { echo "{\"statusCheckRollup\":[{\"conclusion\":\"SUCCESS\"},{\"conclusion\":\"$1\"}]}"; }

merge_is() { "$root/skills/heel-settings/settings.sh" --project app set Merge "$1" >/dev/null; }

# labelled <workspace>: its lead's pane has the label of review.sh, for a reviewer that lives.
labelled() {
  jq -c --arg id "$1:p1" --arg pid "$$" 'if .pane_id == $id then .tokens = {working: "working", "review_7-1": "\($pid) check 3f2a1c9"} else . end' "$FAKE/agents" >"$T/agents"
  mv "$T/agents" "$FAKE/agents"
}

# --- With the real git and processes ---

each_topic_is_one_row_under_the_stage_names() {
  merge_is me
  topic w1 feat/x working; topic w2 fix/y "done"
  github open fix/y 12 "fix: y" "$(checks SUCCESS)"
  github merged feat/old 11 "feat: old"
  report 113 22
  has "2 open · 1 recently merged"
  equals "$(grep -c "work    PR      CI      review  merged" <<<"$out")" 1
  equals "$(row feat-x)" "▌ ▸ feat-x        working      ◉━━━━━━━○───────○───────○───────○  0m"
  equals "$(row fix-y)" "▌ ✓ fix-y         to check     ●━━━━━━━●━━━━━━━●━━━━━━━◉───────○  0m  #12"
  in_order "work    PR" feat-x fix-y merged "#11" "feat: old"
}

without_github_git_says_how_far_it_is() {
  local each
  merge_is you; touch "$FAKE/not-github"
  for each in "1 working" "2 idle" "3 idle" "4 idle" "5 blocked" "6 idle" "7 idle" "8 idle"; do topic "w${each% *}" "feat/t${each% *}" "${each#* }"; done
  for each in 1 3 4 5 6 7; do git -C "$T/worktrees/feat-t$each" commit -q --allow-empty -m "feat: t$each"; done   # 2 and 8 have none
  git config branch.feat/t4.coordChecked "$(git rev-parse feat/t4)"; labelled w6
  git merge -q --no-ff -m "Merge branch 'feat/t7'" feat/t7
  git -C "$T/worktrees/feat-t8" merge -q --ff-only main     # it only follows, and has done nothing
  topic w9 feat/t9 idle; git -C "$T/worktrees/feat-t9" commit -q --allow-empty -m "a try"; git -C "$T/worktrees/feat-t9" reset -q --hard main
  report 113 30
  has "9 open · 1 recently merged · not on GitHub"; lacks "gh can't read"
  has "work    review  merged"
  [[ $(row feat-t1) == *"working      ◉━━━━━━━○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t2) == *"idle         ◉───────○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t3) == *"to check     ●━━━━━━━◉───────○  0m" ]] || fail "$out"
  [[ $(row feat-t4) == *"your review  ●━━━━━━━●───────○  0m" ]] || fail "$out"
  [[ $(row feat-t5) == *"needs you    ◉───────○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t6) == *"reviewing    ●━━━━━━━◉━━━━━━━○  0m" ]] || fail "$out"
  [[ $(row feat-t7) == *"idle         ●━━━━━━━●━━━━━━━●  0m" ]] || fail "$out"
  [[ $(row feat-t8) == *"idle         ◉───────○───────○  0m" ]] || fail "$out"
  [[ $(row feat-t9) == *"idle         ◉───────○───────○  0m" ]] || fail "$out"
  has "  ✓ feat: t7"
  passes "$pane" report --chat
  has "**app** · 9 open · 1 needs you · not on GitHub"
  has "- **feat-t2**: idle"$'\n'; has "- **feat-t4**: your review · reviewed"$'\n'; has "- **feat-t7**: idle · merged"$'\n'
  has "- feat: t7"; lacks "pull request"
}

only_commits_still_on_a_branch_can_be_merged() {
  local n tree
  touch "$FAKE/not-github"
  made() { git -C "$tree" commit -q --allow-empty -m "$1"; }
  for n in 1 2 3 4 5 6; do
    topic "w$n" "feat/t$n" idle; tree="$T/worktrees/feat-t$n"; made "one $n"
    case $n in
      1) made two; git -C "$tree" reset -q --hard HEAD~1; git merge -q --no-ff -m "Merge it" "feat/t$n" ;;
      2) git -C "$tree" switch -q -C "feat/t$n" main ;;                          # thrown away, from here on
      3) git -C "$tree" switch -q --detach; git branch -q -f "feat/t$n" main; git -C "$tree" switch -q "feat/t$n" ;;
      4) git -C "$tree" rebase -q main; git merge -q "feat/t$n" ;;               # its commit is another one now
      5) git -C "$tree" reset -q --hard main; git -C "$tree" rebase -q main ;;
      6) git merge -q --no-ff -m "Merge it" "feat/t$n"; git -C "$tree" reset -q --hard main ;;   # it follows after its merge
    esac
  done
  report 113 30
  for n in 1 4 6; do [[ $(row "feat-t$n") == *" ●━━━━━━━●━━━━━━━●  0m" ]] || fail "$n isn't merged" "$out"; done
  for n in 2 3 5; do [[ $(row "feat-t$n") == *" ◉───────○───────○  0m" ]] || fail "$n has nothing" "$out"; done
}

what_was_merged_without_github_is_from_git() {
  local n
  git remote remove origin; touch "$FAKE/gh-down"   # git alone tells that there's no GitHub
  for n in 1 2; do
    git worktree add -q -b "feat/m$n" "$T/m$n"; GIT_COMMITTER_DATE="2026-03-0${n}T00:00:00Z" git -C "$T/m$n" commit -q --allow-empty -m "feat: m$n"
  done
  git merge -q feat/m1                                   # only ahead: that leaves no commit
  GIT_COMMITTER_DATE="2026-03-03T00:00:00Z" git merge -q -m "Merge it" feat/m2
  git commit -q --allow-empty -m "by hand"
  report 50 22
  has "not on GitHub"
  in_order merged "✓ feat: m2" "✓ feat: m1"
  lacks "by hand"; lacks "Merge it"; lacks "can't read"
}

# What the agent there runs is found below the shell of its pane, for as long as it runs.
while_tests_run_the_row_says_so() {
  topic w1 feat/a working
  mkdir "$T/tests"; : >"$T/go"
  # shellcheck disable=SC2016  # $T is set there too
  printf '%s\n' 'echo $$ >"$T/pid"' 'while [[ -e $T/go ]]; do sleep 0.1; done' >"$T/tests/run.sh"
  # shellcheck disable=SC2016
  (cd "$T" && T="$T" exec bash -c '"$@"; :' agent bash -c '"$@"; :' tool bash tests/run.sh) 2>/dev/null & local shell=$!
  jq -nc --argjson shell "$shell" '{pane_id: "w1:p1", shell: $shell, runs: ""}' >>"$FAKE/panes"
  for _ in {1..400}; do [[ ! -s $T/pid ]] || break; sleep 0.05; done
  report 113 22
  [[ $(row feat-a) == *"▸ feat-a"*"running tests ◉━━━━━━━○───────○"* ]] || fail "$out"
  kill -9 "$(cat "$T/pid")"; wait "$shell"   # nobody could have said so
  report 113 22
  [[ $(row feat-a) == *"working      ◉"* ]] || fail "$out"
}

# What a topic waits for is asked of the script that the coordinator goes by, and what is queued of start-lead.sh's file.
it_goes_by_the_scripts_for_what_stands_still() {
  topic w1 feat/a working; topic w2 feat/b idle; commit "$T/worktrees/feat-a"
  "$root/skills/heel-watch/topic.sh" feat/b waits feat/a >/dev/null
  "$root/skills/heel-settings/settings.sh" --project app set Workers 1 >/dev/null
  echo "do x" >"$T/x.md"; passes "$root/skills/heel-kickoff/start-lead.sh" fix/late --brief "$T/x.md"; has "queued fix/late"
  report 113 22
  [[ $(row feat-b) == *" waiting "* && $(row fix-late) == *" queued "* ]] || fail "$out"
  in_order feat-a feat-b "    for feat-a" fix-late "    limited by Busy at once (1)"
  # Renamed, it has the same row as before.
  git -C "$T/worktrees/feat-a" branch -m feat/better; report 113 22; has "    for feat-a"
  git -C "$T/worktrees/feat-a" branch -m feat/a
  github merged feat/a 2 a '{"mergedAt": "2099-01-01T00:00:00Z", "closedAt": "2099-01-01T00:00:00Z", "mergeCommit": {"oid": "0123456789012345678901234567890123456789"}}'
  report 113 22; [[ $(row feat-b) == *" idle "* ]] || fail "$out"; has "    feat-a is merged, so it can go on"
  # The report only looks: that is still for the coordinator to be told.
  passes "$root/skills/heel-watch/waiting.sh"; has "go    feat/b"
}

# --- In a real terminal ---

# What a pane that ended left behind: the shell gets no codes from the mouse, and its screen back.
given_back() {
  has "\\x1b[?1006l\\x1b[?1000l\\x1b[?2031l\\x1b[0m\\x1b[?25h\\x1b[?1049l"
  [[ $1 == kill ]] || lacks "not as before"   # a shell sets its input again by itself
}

it_moves_until_nobody_sees_it() {
  topic w1 feat/x working; topic w2 feat/y blocked
  herdr_socket
  passes clicks draws ⠹ draws ⠴ run "touch '$FAKE/hidden'" still kill
  given_back kill
  out=$(cat "$FAKE/drawn")
  [[ $out == $'\033[?1049h\033[?25l'* ]] || fail "it didn't take the screen"
  has $'\033[?2026h'; lacks $'\033[2J'   # it's never cleared
}

# opened: the pages that the browser was asked for, one per line.
opened() { cat "$T/opened" 2>/dev/null; }
# focused: the panes that herdr was asked to go to.
focused() { grep agent.focus "$FAKE/told" 2>/dev/null | jq -r .params.target; }
# attached <line>...: the processes on this computer, each with its number, its parent's and its command.
attached() {
  printf '%s\n' "$@" >"$T/processes"
  printf '#!/bin/sh\ncat "%s"\n' "$T/processes" >"$T/bin/ps"
  chmod +x "$T/bin/ps"
}
# clickable: two topics, one with a pull request, and a merged one whose lead is gone. The browser is a file.
clickable() {
  animations_are off; herdr_socket
  mkdir "$T/bin"
  printf '#!/bin/sh\nprintf "%%s\\n" "$@" >>"%s"\n' "$T/opened" >"$T/bin/open"
  chmod +x "$T/bin/open"; cp "$T/bin/open" "$T/bin/xdg-open"
  attached "9 1 herdr"
  export PATH="$T/bin:$PATH"
  topic w1 feat/x working; topic w2 fix/y idle
  worktree feat/gone; workspace w3 "$path" feat-gone
  jq -nc '{workspace_id: "w3", tab_id: "w3:t1", number: 1}' >>"$FAKE/tabs"
  github open fix/y 12 "fix: y" '{"url": "https://github.com/example/app/pull/12"}'
  github merged feat/gone 11 "feat: gone" '{"url": "https://github.com/example/app/pull/11"}'
}

a_click_goes_to_the_lead_or_the_pull_request() {
  clickable
  local page=https://github.com/example/app/pull to=(agent.focus "$FAKE/told") web="$T/opened"
  # First what does nothing, also later: a drag, the wheel, the headings and keys. The topic without a lead, and its line in
  # the list of merged ones, go to its pull request. Then in a small pane, and back in a large one.
  passes clicks quick drag feat-x wheel fix-y wheel "feat: gone" row "work    PR" row "3 open" row "merged" keys $'x\r\x1a\x1b[A' \
    row feat-x wrote 1 "${to[@]}" row "feat-gone " wrote 1 /pull/11 "$web" number "#12" wrote 1 /pull/12 "$web" \
    row "feat: gone" wrote 2 /pull/11 "$web" row fix-y wrote 2 "${to[@]}" \
    size 62 9 shows "●━●━◉─○" number "#12" wrote 2 /pull/12 "$web" size 113 22 shows "work    PR" row feat-x wrote 3 "${to[@]}" term
  given_back term
  equals "$(focused)" $'w1:p1\nw2:p1\nw1:p1'
  equals "$(opened)" "$page/11"$'\n'"$page/12"$'\n'"$page/11"$'\n'"$page/12"
  not_called "herdr "   # all of it over the socket
  # With a theme that says all colors, the terminal isn't asked for its own.
  out=$(cat "$FAKE/drawn"); lacks "[?996n"
}

# herdr passes what is copied (OSC 52) on to the computer of the one who clicked.
a_click_from_another_computer_copies_the_address() {
  local url=https://github.com/example/app/pull web="$T/opened"
  clickable
  attached "9 1 /usr/bin/herdr remote-client-bridge"
  printf '%s\n' "9 1 /usr/bin/herdr remote-client-bridge" "10 1 herdr" >"$T/both"
  # Then someone sits here too, and herdr doesn't say who clicked.
  passes clicks quick number "#12" shows "copied: $url/12" run "mv '$T/both' '$T/processes'; ls '$T/opened' 2>/dev/null" \
    number "#11" shows "copied: $url/11" wrote 1 /pull/11 "$web" int
  given_back int
  equals "$(cat "$FAKE/copied")" "$url/12"$'\n'"$url/11"
  equals "$(opened)" "$url/11"
}

# in_terminal <screen>: that pane, in a terminal that is dark and turns light once the pane is drawn in dark. Prints
# whether it was asked, which of herdr's default themes the pane was drawn in, by the color of its small print, and more.
in_terminal() {
  python3 -I - "$pane" "$1" <<'PY'
import fcntl, os, pty, re, select, signal, struct, sys, termios, time
DRAWN = {b'38;2;127;132;156m': 'dark', b'38;2;140;143;161m': 'light'}
pid, tty = pty.fork()
if not pid:
    os.execv(sys.argv[1], sys.argv[1:])
fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', 22, 113, 0, 0))
out, light, asked, drawn, end = b'', 1, 0, [], time.time() + 20
while time.time() < end:
    if not select.select([tty], [], [], 0.1)[0]:
        continue
    data = os.read(tty, 65536)
    out += data
    for _ in re.findall(rb'\x1b\[\?996n', data):
        asked += 1
        os.write(tty, b'\x1b[?997;%dn\x1b]11;rgb:10/10/10\x1b\\\x1b]4;15;rgb:f0/f0/f0\x1b\\' % light)   # and the last one
    for color in re.findall(b'|'.join(DRAWN), data):
        if drawn[-1:] != [DRAWN[color]]:
            drawn.append(DRAWN[color])
            if light == 2:
                end = min(end, time.time() + 0.5)   # it stays so
    if drawn and light == 1:
        light = 2
        os.write(tty, b'\x1b[?997;2n')
os.kill(pid, signal.SIGTERM)
while True:
    try:
        data = os.read(tty, 65536)
    except OSError:
        break
    if not data:
        break
    out += data
says = {'echoed': b'997;', 'told to stop': b'\x1b[?2031l', 'takes clicks': b'\x1b[?1000h', 'moves': '⠹'.encode()}
print('asked' if asked else 'not asked', *drawn, *(word for word, code in says.items() if code in out))
PY
}

# In a pane without anything to click, the mouse stays herdr's.
a_pane_switches_with_the_terminal_and_only_the_report_takes_clicks() {
  local config="$HOME/.config/herdr/config.toml"
  topic w1 feat/x working; animations_are off
  mkdir -p "$(dirname "$config")"; echo $'[theme]\nauto_switch = true' >"$config"
  equals "$(in_terminal report)" "asked dark light told to stop takes clicks"
  mv "$HOME/.config/heel/state" "$T/before"
  equals "$(in_terminal usage)" "asked dark light told to stop"
  # What has no terminal goes by what a pane heard last.
  passes "$program" theme claude
  equals "$(jq -r .base "$HOME/.claude/themes/heel-theme.json")" light
  equals "$("$program" theme | grep yellow)" "yellow #df8e1d"
}

# typed_after: what a shell gets as typed after Ctrl-C ended the report while a slow terminal was still saying its colors, and
# how it ended.
typed_after() {
  python3 -I - "$pane" report <<'PY'
import fcntl, os, pty, re, select, signal, struct, sys, termios, time
pid, tty = pty.fork()
if not pid:
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    os.execvp('bash', ['bash', '-c', 'trap : INT; "$1" "$2"; echo "ended $?"; IFS= read -rs -t 1 -n 1 typed; printf "typed: %q." "$typed"', '-', *sys.argv[1:3]])
fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', 22, 113, 0, 0))
out, answers, next_one, end = b'', None, 0, time.time() + 15
while time.time() < end and b'typed: ' not in out:
    if answers and time.time() > next_one:
        os.write(tty, answers.pop(0))
        next_one = time.time() + 0.05
    if not select.select([tty], [], [], 0.01)[0]:
        continue
    try:
        out += os.read(tty, 65536)
    except OSError:
        break
    if answers is None and b'\x1b]4;15;?' in out:
        answers = [b'\x1b]%d;rgb:10/10/10\x1b\\' % n for n in (10, 11)] + [b'\x1b]4;%d;rgb:10/10/10\x1b\\' % n for n in range(16)]
        next_one = time.time() + 0.3   # the first one comes after Ctrl-C
        os.write(tty, b'\x03')
print(*re.findall(rb'ended \d+|typed: [^.]*', out), 'echoed' if b'rgb:' in out else '')
PY
}

# A plain folder, with the other agents of its herdr workspace. The flag has to reach the program, which refuses it else.
without_a_repository_it_lists_the_other_agents() {
  mkdir "$T/desk"; cd "$T/desk" || exit 1; export HERDR_WORKSPACE_ID=wD
  agent wD desk-coord working; agent wD trip-ideas blocked; agent wX other working
  report 113 22 --no-repo
  in_order "desk" "1 open" trip-ideas "needs you"; lacks desk-coord; lacks other; lacks PR; not_called "gh "
  exits 1 "$pane" report --once; has "use --no-repo for a plain folder"
}

a_slow_terminals_answers_are_not_typed_into_the_shell() {
  mkdir -p "$HOME/.config/herdr"; echo $'[theme]\nname = "terminal"' >"$HOME/.config/herdr/config.toml"
  equals "$(typed_after)" "b'ended 0' b\"typed: ''\" "
}

a_theme_that_only_herdr_knows_is_named() {
  topic w1 feat/x working
  mkdir -p "$HOME/.config/herdr"; echo $'[theme]\nname = "aurora"' >"$HOME/.config/herdr/config.toml"
  report 113 22
  has "1 open · herdr's theme aurora is new here: heel update"
  # herdr doesn't know it either, and has its default then.
  echo 'unknown theme name theme.name = "aurora"; using "catppuccin"; valid themes: catppuccin' >"$FAKE/config-problem"
  report 113 22
  lacks aurora
}

check each_topic_is_one_row_under_the_stage_names
check without_github_git_says_how_far_it_is
check only_commits_still_on_a_branch_can_be_merged
check what_was_merged_without_github_is_from_git
check while_tests_run_the_row_says_so
check it_goes_by_the_scripts_for_what_stands_still
check it_moves_until_nobody_sees_it
check a_click_goes_to_the_lead_or_the_pull_request
check a_click_from_another_computer_copies_the_address
check a_pane_switches_with_the_terminal_and_only_the_report_takes_clicks
check without_a_repository_it_lists_the_other_agents
check a_slow_terminals_answers_are_not_typed_into_the_shell
check a_theme_that_only_herdr_knows_is_named
finish
