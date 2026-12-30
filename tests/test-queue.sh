#!/usr/bin/env bash
# Topics that wait for a place, with the real git, several starts at once, and one that is killed. What start-lead.sh and queue.sh say and
# do is in dashboard/src/lead/tests/ and dashboard/src/queue/tests/, in a made-up world, and the lock and the file in dashboard/src/ask/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/heel-kickoff/start-lead.sh"
queue="$root/skills/heel-kickoff/queue.sh"
limit() { "$root/skills/heel-settings/settings.sh" set Workers "$1" >/dev/null; }
# leads_run: a lead that is started runs from then on, and works once it has its brief.
leads_run() { touch "$FAKE/lists-new" "$FAKE/leads-run"; }
# is <name> <status>: herdr says that of an agent from now on, or "gone".
is() {
  jq -c --arg name "$1" --arg status "$2" 'if .name != $name then . elif $status == "gone" then empty else .agent_status = $status end' \
    "$FAKE/agents" >"$FAKE/agents.new"
  mv "$FAKE/agents.new" "$FAKE/agents"
}
# full: a limit of 1, and a lead that works.
full() { leads_run; limit 1; workspace w1 "$T/worktrees/1" feat-a; agent w1 feat-a working; }
# brief <name>: a file with a brief, of several lines and with what a shell or JSON could trip over.
# shellcheck disable=SC2016  # it's to come out as it is
brief() { printf 'From the coordinator: %s\n\n> it'\''s "50%%" $HOME \\n off\n\n## Done' "$1" >"$T/$1.md"; echo "$T/$1.md"; }
file() { echo "$HOME/.config/heel/state/queue.$(git config coord.queue).json"; }
lock() { echo "$(dirname "$(file)")/$(basename "$(file)" .json).lock"; }
# process: this one, as the lock has it.
process() { bash -c 'source "$1"; echo "$2 $(started "$2")"' x "$root/bin/lock.sh" "$$"; }
queued() { if [[ -e $(file) ]]; then jq -r '.[].branch' "$(file)" | paste -sd' ' -; fi; }
prompted() { grep -cF "herdr agent prompt $1 " "$FAKE/calls" || true; }

it_starts_with_all_of_that_once_there_is_a_place() {
  full; passes "$start" fix/x --brief "$(brief x)" --setup 'touch ready' --model opus --effort high
  # A new session knows nothing of it but what the file has, and the file it came from is gone. Main went on meanwhile.
  rm "$T/x.md"; is feat-a idle
  git clone -q "$T/origin.git" "$T/other"; commit "$T/other"; git -C "$T/other" push -q
  passes "$queue" --next; has "start fix/x"; has "start-lead.sh fix/x"
  passes "$start" fix/x
  has "it has its brief"; has "model opus, effort high"
  [[ -e $HOME/.herdr/worktrees/app/fix-x/ready ]] || fail "its setup didn't run"
  equals "$(git rev-parse fix/x)" "$(git -C "$T/origin.git" rev-parse main)"
  called "it's \"50%\" \$HOME \\n off"
  equals "$(queued)" ""; [[ ! -e $(file) ]] || fail "the file is still there"
}

# No lead's turn ends then, so whoever sets it is told.
a_new_limit_says_what_can_start() {
  local n settings="$root/skills/heel-settings/settings.sh"
  full; for n in x y z; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  passes "$settings" set 'Busy at once' 3; has "start fix/x"; has "start fix/y"; lacks fix/z
  passes "$settings" set Workers 1; lacks "start fix"
  passes "$settings" pick Workers 2; equals "$out" "fix/x can start now: tell the coordinator"
  passes "$settings" pick Workers 'no limit'; equals "$out" "fix/x and 2 more can start now: tell the coordinator"
  limit 1; passes "$settings" --shared set Workers 9; lacks "start fix"
  passes "$settings" remove Workers; has "start fix/z"
  # Not where it says nothing about this repository, or for another setting.
  passes "$settings" --project other set Workers 5; lacks "start fix"; passes "$settings" set Review skim; lacks "start fix"
}

# A crash ends no turn either.
a_lead_that_is_gone_says_what_can_start() {
  local wait_agent="$root/skills/heel-watch/wait-agent.sh"
  full; passes "$start" fix/x --brief "$(brief x)"; worktree web-coord; cd "$path" || exit 1
  jq -c --arg cwd "$T" '.cwd = $cwd' "$FAKE/agents" >"$T/agents"; cp "$T/agents" "$FAKE/agents"
  # It's gone while this waits for its turn to end.
  mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\n[[ "$1 $2" != "agent wait" ]] || { : >%q; exit 1; }\nexec %q "$@"\n' "$FAKE/agents" "$root/tests/fakes/herdr" >"$T/bin/herdr"
  chmod +x "$T/bin/herdr"
  PATH="$T/bin:$PATH" exits 1 "$wait_agent" feat-a; has "feat-a gone"; has "start fix/x"
  cp "$T/agents" "$FAKE/agents"; PATH="$T/bin:$PATH" exits 1 "$wait_agent" feat-a --next; has "feat-a gone"; has "start fix/x"
  # Or it was gone before.
  exits 1 "$wait_agent" feat-a; has "no live agent named feat-a"; has "start fix/x"
  # A lead whose worker is gone starts no other lead.
  worktree feat/a; cd "$path" || exit 1; exits 1 "$wait_agent" feat-a-tests; equals "$out" "no live agent named feat-a-tests"
}

# Several at once, as a coordinator starts them: only as many as there are places.
of_several_starts_at_once_only_one_finds_the_place() {
  local n
  leads_run; limit 1
  for n in 1 2 3 4 5; do "$start" "fix/n$n" --brief "$(brief "n$n")" --setup 'sleep 1' >"$T/out$n" 2>&1 & done
  wait
  equals "$(cat "$T"/out? | grep -c '^lead ')" 1
  equals "$(cat "$T"/out? | grep -c '^queued ')" 4
  equals "$(jq length "$(file)")" 4
}

# Both have looked before one of them has the lock: that is held here until then.
of_two_starts_of_one_topic_only_one_goes_on() {
  local n
  leads_run; limit 3; git config coord.queue abc; mkdir -p "$(dirname "$(file)")"; ln -s "$(process)" "$(lock)"
  for n in 1 2; do "$start" fix/x --brief "$(brief "$n")" --setup "touch $T/began; until [[ -e $T/end ]]; do sleep 0.1; done" >"$T/out$n" 2>&1 & done
  sleep 1; rm "$(lock)"
  soon test -e "$T/began"; soon grep -q "is being started already" "$T/out1" "$T/out2"
  # The one that was refused leaves the other's brief where it is.
  equals "$(queued)" fix/x; passes "$queue"; has "it's being started now"
  touch "$T/end"; wait
  equals "$(cat "$T"/out? | grep -c '^lead ')" 1; equals "$(prompted fix-x)" 1; equals "$(queued)" ""
}

# soon <command>...: waits until it succeeds.
soon() { local n; for n in {1..300}; do ! "$@" || return 0; sleep 0.1; done; fail "not within 30 seconds: $*"; }
# killed <signal>: a start of fix/x that ends that way during its setup, which lasts until then.
killed() {
  "$start" fix/x --brief "$(brief x)" --setup "touch $T/began; until [[ -e $T/end ]]; do sleep 0.1; done" >/dev/null 2>&1 &
  local pid=$!
  soon test -e "$T/began"
  # While it runs, nobody else starts it, and it has a place.
  passes "$queue"; has "it's being started now"; passes "$queue" --next; equals "$out" ""
  exits 1 "$start" fix/x; has "fix/x is being started already"
  passes "$start" fix/y --brief "$(brief y)"; has "queued fix/y"
  kill "-$1" "$pid"; touch "$T/end"; wait "$pid"
}

a_start_that_is_killed_is_not_lost() {
  local signal
  leads_run; limit 1
  for signal in KILL TERM; do
    killed "$signal" 2>/dev/null
    equals "$(queued)" "fix/x fix/y"
    passes "$queue" --next; has "its start was cut off"
    # Its worktree is there: it goes on with that.
    passes "$start" fix/x --setup 'touch again'; has "lead fix-x"; equals "$(prompted fix-x)" 1
    [[ -e $HOME/.herdr/worktrees/app/fix-x/again ]] || fail "its setup didn't run again"
    equals "$(queued)" "fix/y"
    # The same once more, for the other signal.
    is fix-x gone; git worktree remove --force "$HOME/.herdr/worktrees/app/fix-x"; git branch -qD fix/x; rm "$(file)" "$T/began" "$T/end" "$FAKE/workspaces"; : >"$FAKE/calls"
    # With its conversation: all this can be within a second, and it would count for the next one.
    rm -r "$HOME/.claude/projects"
  done
}

# Killed between the sending and the note of it, or after that: then its turn ends without a commit, and nobody saw it.
a_brief_that_was_sent_is_not_sent_again() {
  local when
  full; passes "$start" fix/y --brief "$(brief y)"; passes "$start" fix/x --brief "$(brief x)"; passes "$queue" first fix/x; is feat-a idle
  for when in prompt wait; do
    echo "$when" >"$FAKE/kill-after"; run "$start" fix/x 2>/dev/null; [[ $status -eq 137 ]] || fail "it wasn't killed: $status $out"
    equals "$(queued)" "fix/x fix/y"; is fix-x idle
    # The note alone is enough, for an agent without a record of its own.
    if [[ $when == wait ]]; then rm -r "$HOME/.claude/projects"; fi
    if [[ $when == prompt ]]; then passes "$start" fix/x; has "has the brief that was queued"
    else passes "$queue" --next; lacks fix/x; fi
    equals "$(prompted fix-x)" 1; equals "$(queued)" "fix/y"
    is fix-x gone; git worktree remove --force "$HOME/.herdr/worktrees/app/fix-x"; git branch -qD fix/x
    rm "$FAKE/workspaces"; : >"$FAKE/calls"; workspace w1 "$T/worktrees/1" feat-a; rm -rf "$HOME/.claude/projects"
    is feat-a working; passes "$start" fix/x --brief "$(brief x)"; passes "$queue" first fix/x; is feat-a idle
  done
}

# Another repository in a folder of the same name: even a clone of this one.
the_queue_is_this_repositorys_alone() {
  full; passes "$start" fix/x --brief "$(brief x)"; is feat-a idle
  git clone -q "$T/origin.git" "$T/other/app"; cd "$T/other/app" || exit 1
  passes "$queue"; equals "$out" ""; passes "$root/skills/heel-watch/quiet.sh"; lacks fix/x
  passes "$start" fix/x --brief "$(brief other)"; has "lead fix-x"
  equals "$(git -C "$HOME/.herdr/worktrees/app/fix-x" rev-parse --path-format=absolute --git-common-dir)" "$PWD/.git"
  # Its worktree is where this one's would be. That isn't the start of this one that was cut off.
  is fix-x gone; cd "$repo" || exit 1; : >"$FAKE/calls"
  passes "$queue" --next; has "start fix/x"; lacks "cut off"
  exits 1 "$start" fix/x; has "another project's"; not_called "agent start"; equals "$(queued)" fix/x
}

# Where the queue has no name yet, or a broken one: nothing is written anywhere else.
the_queue_gets_a_name_of_its_own() {
  full; git config coord.queue ''; passes "$start" fix/x --brief "$(brief x)"; equals "$(queued)" fix/x
  [[ $(git config coord.queue) =~ ^[0-9]+$ ]] || fail "its name: $(git config coord.queue)"
  equals "$(git status --porcelain)" ""
  # A config that can't be written, as on a full disk: then it isn't queued, and says so.
  git config --unset coord.queue; mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\n[[ "$*" != *"--replace-all coord.queue"* ]] || exit 1\nexec %q "$@"\n' "$(command -v git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  PATH="$T/bin:$PATH" exits 1 "$start" fix/y --brief "$(brief y)"; has "can't keep fix/y in the queue. Nothing was started"
  equals "$(git status --porcelain)" ""; not_called "agent start"
}

# The folder can be renamed: the queue goes with the repository.
the_queue_stays_when_the_folder_is_renamed() {
  full; passes "$start" fix/x --brief "$(brief x)"; is feat-a idle
  mv "$repo" "$T/code/better"; cd "$T/code/better" || exit 1
  passes "$queue" --next; has "start fix/x"
}

# A lock left by a process that was killed doesn't count, and a broken file isn't written over.
what_a_crash_leaves_behind_stops_nothing() {
  full; git config coord.queue abc; mkdir -p "$(dirname "$(file)")"
  sleep 0 & wait $!; ln -s "$! then" "$(lock)"
  # Nor does one that was killed while it took such a lock away, or while it did that for that one's.
  local dead=$!; sleep 0 & wait $!; ln -s "$! then" "$(lock).$dead"; ln -s "$dead then" "$(lock).$dead.$!"
  passes "$start" fix/x --brief "$(brief x)"; equals "$(queued)" fix/x; no_locks
  echo '[{"branch":' >"$(file)"
  exits 1 "$start" fix/y --brief "$(brief y)"; has "can't read the queued topics"; equals "$(cat "$(file)")" '[{"branch":'
}

# Two see the lock of a dead process. The other one has removed it and has its own by the time that this one would. This is the
# lock of the shell, which skills/heel-watch has.
a_live_lock_is_not_taken_for_the_dead_one() {
  full; passes "$start" fix/x --brief "$(brief x)"; sleep 0 & wait $!
  local dead=$! real mine; real=$(command -v ln) mine=$(process)
  ln -s "$dead then" "$(lock)"; mkdir "$T/slow"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\nif [[ ${!#} == *.%s && ! -e %q ]]; then touch %q; rm %q; %q -s %q %q; fi\nexec %q "$@"\n' \
    "$dead" "$T/came" "$T/came" "$(lock)" "$real" "$mine" "$(lock)" "$real" >"$T/slow/ln"; chmod +x "$T/slow/ln"
  # shellcheck source=bin/lock.sh disable=SC2034  # $data is for what it sources
  ( source "$root/bin/lock.sh"; export PATH="$T/slow:$PATH"; data="$HOME/.config/heel"; die() { echo "$*"; exit 1; }
    locked "$(basename "$(file)" .json)" rm "$(file)" ) >"$T/out" 2>&1 &
  soon test -e "$T/came"; sleep 1
  equals "$(readlink "$(lock)")" "$mine"; equals "$(queued)" fix/x
  rm "$(lock)"; wait $! || fail "$(cat "$T/out")"; equals "$(queued)" ""
  no_locks
}
no_locks() { equals "$(find "$(dirname "$(file)")" -name '*.lock*')" ""; }

wrong_calls_print_the_usage() {
  exits 2 "$queue" --nonsense; exits 2 "$queue" drop; has "queue.sh drop <branch>"
  exits 1 "$queue" drop fix/x; equals "$out" "queue.sh: fix/x isn't queued"
  # As git says it, outside of any repository.
  cd "$T" || exit 1; exits 128 "$queue"; has "not a git repository"
}

# Another one can have the place then.
what_can_start_is_said_after_a_change() {
  full; for n in x y; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  passes "$queue" first fix/y; equals "$out" "fix/y goes first"; is feat-a idle
  passes "$queue" drop fix/y; equals "${out%%$'\n'*}" "fix/y isn't queued any more"; has "start fix/x"; equals "$(wc -l <<<"$out" | xargs)" 2
}

check it_starts_with_all_of_that_once_there_is_a_place
check a_new_limit_says_what_can_start
check a_lead_that_is_gone_says_what_can_start
check of_several_starts_at_once_only_one_finds_the_place
check of_two_starts_of_one_topic_only_one_goes_on
check a_start_that_is_killed_is_not_lost
check a_brief_that_was_sent_is_not_sent_again
check the_queue_is_this_repositorys_alone
check the_queue_gets_a_name_of_its_own
check the_queue_stays_when_the_folder_is_renamed
check what_a_crash_leaves_behind_stops_nothing
check a_live_lock_is_not_taken_for_the_dead_one
check wrong_calls_print_the_usage
check what_can_start_is_said_after_a_change
finish
