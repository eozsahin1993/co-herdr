#!/usr/bin/env bash
# What the dashboard's panes cost to run, with 20 made-up topics. CI runs this on every
# pull request, beside tests/run.sh, which doesn't: it takes two minutes.
#
#   tests/perf.sh [--main <checkout of main>] [<checkout>]
#
# It runs `coh report` and `coh usage` of that checkout, by default this one, each in a
# terminal of its own, and fails if one goes over a limit in tests/perf.py. With --main
# it also runs main's beside them, to compare. Needs bash, git, jq and python3.
# It only sees the panes, from outside. What herdr spends on drawing what they write isn't in it.
# shellcheck disable=SC2016  # the $names in single quotes are jq's, and the shims' own
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

main=""
if [[ ${1:-} == --main ]]; then main=$(cd "${2:?}" && pwd -P) || exit 2; shift 2; fi
judged=$(cd "${1:-$root}" && pwd -P) || exit 2
results=$(mktemp -d) && [[ -n $results && -d $results ]] || exit 1
trap 'rm -rf "$results"' EXIT

# shim <command> <what it runs>: that command, but each call is counted first.
shim() {
  printf '#!/bin/sh\n[ -z "${PERF_CALLS:-}" ] || printf "%%s\\0" "%s $*" >"$PERF_CALLS"\nexec "%s" "$@"\n' "$1" "$2" >"$T/bin/$1"
  chmod +x "$T/bin/$1"
}

# reply <topic> <when> <tokens>: a line in the log of that topic's session.
reply() {
  jq -nc --arg id "$1-$2-$3" --argjson at "$2" --argjson n "$3" '{type: "assistant", timestamp: ($at | todate),
    message: {id: $id, usage: {input_tokens: 0, output_tokens: $n, cache_creation_input_tokens: 0, cache_read_input_tokens: ($n * 4)}}}'
}

# Twenty topics in every state the panes know, each with a session, a log and tokens today.
topics() {
  local i n status now log fields checks
  now=$(/bin/date +%s)
  "$code/skills/coh-settings/settings.sh" --project app set Merge me >/dev/null
  for i in {1..20}; do
    n=$(printf 'topic-%02d' "$i"); path="$HOME/.herdr/worktrees/app/feat-$n"
    case $i in [1-8]) status=working ;; 9|10) status=blocked ;; 1[1-5]) status="done" ;; *) status=idle ;; esac
    git -C "$repo" worktree add -q -b "feat/$n" "$path" origin/main
    workspace "w$i" "$path" "feat-$n" "$status"
    jq -nc --arg ws "w$i" '{workspace_id: $ws, tab_id: "\($ws):t1", number: 1}' >>"$FAKE/tabs"
    jq -nc --arg ws "w$i" --arg name "feat-$n" --arg status "$status" --arg cwd "$path" --arg title "What $n is about" \
      '{workspace_id: $ws, tab_id: "\($ws):t1", pane_id: "\($ws):p1", name: $name, agent_status: $status, state_change_seq: 1,
        cwd: $cwd, agent_session: {value: "s1"}, terminal_title_stripped: $title}' >>"$FAKE/agents"
    (( i % 5 )) || jq -nc --arg ws "w$i" --arg name "feat-$n-tests" --arg cwd "$path" \
      '{workspace_id: $ws, tab_id: "\($ws):t2", pane_id: "\($ws):p2", name: $name, agent_status: "working", state_change_seq: 1, cwd: $cwd}' >>"$FAKE/agents"
    # Every other one has a pull request, its checks passed, failed or running.
    case $((i % 3)) in 0) checks=SUCCESS ;; 1) checks=FAILURE ;; *) checks="" ;; esac
    fields=$(jq -nc --arg end "$checks" '{statusCheckRollup: [{conclusion: "SUCCESS"}, {conclusion: $end}]}')
    (( i % 2 )) || github open "feat/$n" "$i" "feat: $n" "$fields"
    github merged "feat/old-$i" "$((100 + i))" "feat: old $i"
    log="$HOME/.claude/projects/${path//[^a-zA-Z0-9]/-}/s1.jsonl"
    mkdir -p "$(dirname "$log")"
    { jq -nc --arg cwd "$path" '{type: "user", cwd: $cwd, message: {content: "go"}}'
      # The first three are active: until 60 seconds from now, when the minutes change too.
      reply "$n" $((now - (i <= 3 ? 30 : 3600) )) $((i * 10000))
      [[ $status != blocked ]] || jq -nc '{type: "assistant", message: {content: [{type: "tool_use", id: "t1",
        name: "AskUserQuestion", input: {questions: [{question: "Which of the two?"}]}}]}}'
    } >"$log"
  done
  jq -nc --arg dir "$repo" --argjson now "$now" '{cwd: $dir, workspace: {project_dir: $dir}, rate_limits: {
      five_hour: {used_percentage: 42, resets_at: ($now + 130 * 60 + 60)}, seven_day: {used_percentage: 91, resets_at: ($now + 3000 * 60 + 60)}}}' |
    "$code/dashboard/status-line.sh" >/dev/null
}
github() {
  local more=${5:-}
  jq -nc --arg state "$1" --arg branch "$2" --argjson number "$3" --arg title "$4" --argjson more "${more:-"{}"}" \
    '{state: $state, branch: $branch, headRefName: $branch, number: $number, title: $title} + $more' >>"$FAKE/pulls"
}

# measure <name> <checkout>: both its panes at the same time, into $results.
measure() {
  code=$2
  local hour status=0 pids=() log
  setup
  mkdir -p "$T/bin" "$HOME/.claude/co-herdr"
  ln -s "$code/dashboard" "$HOME/.claude/co-herdr/dashboard"
  shim git "$(command -v git)"; shim herdr "$root/tests/fakes/herdr"; shim gh "$root/tests/fakes/gh"
  # Noon there, whatever the hour is here: tokens are counted by day.
  hour=$(/bin/date -u +%H); hour=$((10#$hour))
  export PATH="$T/bin:$PATH" TZ="XXX$((hour - 12))"
  topics
  log="$HOME/.claude/projects/${HOME//[^a-zA-Z0-9]/-}--herdr-worktrees-app-feat-topic-01/s1.jsonl"
  [[ -e $log ]] || fail "no log for topic-01: $log"
  # What changes once, on the way: topic-19 is done, and topic-01 has used some more tokens.
  jq -c 'if .workspace_id == "w19" then .agent_status = "done" | .state_change_seq = 2 else . end' "$FAKE/agents" >"$T/agents"
  reply topic-01 "$(($(/bin/date +%s) + 70))" 2000 >"$T/more"
  python3 -I "$root/tests/perf.py" run "$results/$1.report" "$T/report" "mv '$T/agents' '$FAKE/agents'" \
    "$code/bin/coh" report & pids+=($!)
  python3 -I "$root/tests/perf.py" run "$results/$1.usage" "$T/usage" "cat '$T/more' >>'$log'" \
    "$code/bin/coh" usage & pids+=($!)
  for pid in "${pids[@]}"; do wait "$pid" || status=1; done
  [[ ! -s $FAKE/unknown ]] || fail "a fake got a call it doesn't know: $(cat "$FAKE/unknown")"
  return "$status"
}

echo "measuring for two minutes: $judged${main:+, and $main to compare}" >&2
if [[ -n $main ]]; then ( measure main "$main" ) & fi
( measure judged "$judged" ); status=$?
if [[ -n $main ]]; then wait $! || echo "the one to compare with couldn't be measured" >&2; fi
[[ $status -eq 0 ]] || { echo "FAIL  perf: couldn't measure $judged" >&2; exit 1; }
python3 -I "$root/tests/perf.py" judge "$results"
