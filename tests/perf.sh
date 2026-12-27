#!/usr/bin/env bash
# What the dashboard's panes cost to run, with 20 made-up topics. CI runs this on every
# pull request, beside tests/run.sh, which doesn't: it takes two minutes.
#
#   tests/perf.sh [--main <checkout of main>] [<checkout>]
#
# It runs `coh report` and `coh usage` of that checkout, by default this one, each in a
# terminal of its own, once with its tab shown and once hidden, both without and with animations,
# and fails if one goes over a limit in tests/perf.py. With --main it also runs main's beside
# them, without animations, to compare. Needs bash,
# git, jq and python3.
# It only sees the panes, from outside. What herdr spends on drawing what they write isn't in it.
# shellcheck disable=SC2016  # the $names in single quotes are jq's, and the shims' own
summary=${GITHUB_STEP_SUMMARY:-}  # lib.sh takes away all of GitHub's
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
  local i n status log fields checks logs=()
  "$code/skills/coh-settings/settings.sh" --project app set Merge me >/dev/null
  "$code/skills/coh-settings/settings.sh" --project app set Animations "$animations" >/dev/null
  # With the agents list of `coh sidebar` in herdr's config, as the report sends what that shows. Not
  # with its bar, which would take the limits out of the usage pane.
  mkdir -p "$HOME/.config/herdr"
  "$code/dashboard/sidebar.sh" | awk '/^\[/ { agents = /^\[ui\.sidebar\.agents\]/ } agents' >"$HOME/.config/herdr/config.toml"
  grep -q '^rows' "$HOME/.config/herdr/config.toml" || fail "no agents list from coh sidebar"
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
    logs+=("$log")
    { jq -nc --arg cwd "$path" '{type: "user", cwd: $cwd, message: {content: "go"}}'
      [[ $status != blocked ]] || jq -nc '{type: "assistant", message: {content: [{type: "tool_use", id: "t1",
        name: "AskUserQuestion", input: {questions: [{question: "Which of the two?"}]}}]}}'
    } >"$log"
  done
  # What goes by the time comes last, as all the above can take a while on a busy machine. The first
  # three topics are active: until 60 seconds from now, when the minutes change too. The run counts from now, too.
  now=$(/bin/date +%s); export PERF_BEGUN=$now
  for i in {1..20}; do
    reply "$(printf 'topic-%02d' "$i")" $((now - (i <= 3 ? 30 : 3600) )) $((i * 10000)) >>"${logs[i - 1]}"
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

# in_front <workspace>: what herdr answers when that one is on the screen. The panes are in wMain, in
# its active tab, which is on the screen only if its workspace is.
in_front() {
  jq -c --arg ws "$1" '.focused = (.workspace_id == $ws) | .active_tab_id = .workspace_id + ":t1"' "$FAKE/workspaces" >"$T/workspaces"
  jq -c --arg tab "$1:t1" '.focused = (.tab_id == $tab)' "$FAKE/tabs" >"$T/tabs"
  mv "$T/workspaces" "$FAKE/workspaces"; mv "$T/tabs" "$FAKE/tabs"
}

# measure <name> <checkout> shown|hidden off|on: both its panes at the same time, into $results.
measure() {
  code=$2
  local mode=$3 animations=$4 end="" kind=report
  [[ $mode == shown ]] || end=" hidden"
  if [[ $animations == on ]]; then end+=" on"; kind+=$end; fi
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
  workspace wMain "$repo" coordinator working
  echo '{"workspace_id": "wMain", "tab_id": "wMain:t1", "number": 1}' >>"$FAKE/tabs"
  # Ready for later: the same with the panes in front.
  in_front wMain; cp "$FAKE/workspaces" "$T/shown-workspaces"; cp "$FAKE/tabs" "$T/shown-tabs"
  [[ $mode == shown ]] || in_front w1
  local show="mv '$T/shown-workspaces' '$FAKE/workspaces'; mv '$T/shown-tabs' '$FAKE/tabs'"
  export HERDR_WORKSPACE_ID=wMain HERDR_TAB_ID=wMain:t1 HERDR_BIN_PATH="$T/bin/herdr"
  # What changes once, on the way: topic-19 is done, and topic-01 has used some more tokens.
  jq -c 'if .workspace_id == "w19" then .agent_status = "done" | .state_change_seq = 2 else . end' "$FAKE/agents" >"$T/agents"
  reply topic-01 "$(($(/bin/date +%s) + 45))" 2000 >"$T/more"
  HERDR_PANE_ID=wMain:p2 python3 -I "$root/tests/perf.py" run "$kind" "$results/$1.report$end" "$T/report" "mv '$T/agents' '$FAKE/agents'" "" \
    "$code/bin/coh" report & pids+=($!)
  HERDR_PANE_ID=wMain:p3 python3 -I "$root/tests/perf.py" run "usage$end" "$results/$1.usage$end" "$T/usage" "cat '$T/more' >>'$log'" "$show" \
    "$code/bin/coh" usage & pids+=($!)
  for pid in "${pids[@]}"; do wait "$pid" || status=1; done
  [[ ! -s $FAKE/unknown ]] || fail "a fake got a call it doesn't know: $(cat "$FAKE/unknown")"
  return "$status"
}

echo "measuring for two minutes: $judged${main:+, and $main to compare}" >&2
others=() pids=() status=0
for mode in shown hidden; do
  if [[ -n $main ]]; then ( measure main "$main" "$mode" off ) & others+=($!); fi
  for animations in off on; do ( measure judged "$judged" "$mode" "$animations" ) & pids+=($!); done
done
for pid in ${others[@]+"${others[@]}"}; do wait "$pid" || echo "main couldn't be measured in full" >&2; done
for pid in "${pids[@]}"; do wait "$pid" || status=1; done
[[ $status -eq 0 ]] || { echo "FAIL  perf: couldn't measure $judged" >&2; exit 1; }
GITHUB_STEP_SUMMARY=$summary python3 -I "$root/tests/perf.py" judge "$results"
