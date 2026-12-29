#!/usr/bin/env bash
# Start the lead of one topic: a new herdr worktree on branch <type>/<slug> from
# the latest default branch, the project's setup run in it, and the lead
# in its first tab, "lead", named <type>-<slug>, which then gets its brief.
#
#   start-lead.sh <type>/<slug> --brief <file> [--base <branch>] [--setup '<command>'] [--model <model>] [--effort <effort>]
#   start-lead.sh <type>/<slug> --again <pane> [--model <model>] [--effort <effort>]
#
# If the project's limit on leads and workers at once (Busy at once) is reached, or others wait for a place already,
# it's queued instead, with all of that: see queue.sh. Once there's a place, start-lead.sh <type>/<slug> is enough.
# Without --brief it can't be kept, and is sent afterwards, with `herdr agent prompt`.
#
# Run it from inside the repo, from a herdr pane. Worktrees go to
# ~/.herdr/worktrees/<repo>/<type>-<slug>. --setup runs in the new worktree
# before the lead starts, and prints only if it fails, e.g. --setup 'npm ci' or
# --setup 'python3 -m venv .venv && .venv/bin/pip install -r requirements.txt'.
# --model and --effort are for this lead, e.g. opus and xhigh. Without one of them, it's
# as the project's `Lead model:` says, or else the agent's default.
# --again continues the conversation of a lead that has ended, in its worktree and its pane, for example on another
# model. A restart of herdr brings it back that way then.
set -euo pipefail

usage() { echo "usage: start-lead.sh <type>/<slug> --brief <file> [--base <branch>] [--setup '<command>'] [--model <model>] [--effort <effort>], or start-lead.sh <type>/<slug> --again <pane> [--model <model>] [--effort <effort>]" >&2; exit 2; }

[[ $# -ge 1 ]] || usage
branch=$1; shift
base="" setup="" given_model="" given_effort="" brief="" brief_file="" again=""
while [[ $# -gt 0 ]]; do
  case $1 in
    --brief) brief_file=${2:?}; shift 2 ;;
    --base) base=${2:?}; shift 2 ;;
    --setup) setup=${2:?}; shift 2 ;;
    --again) again=${2:?}; shift 2 ;;
    --model) given_model=${2:?}; shift 2 ;;
    --effort) given_effort=${2:?}; shift 2 ;;
    *) usage ;;
  esac
done

[[ -z $again || -z $base$setup$brief_file ]] || usage

# shellcheck source=skills/heel-kickoff/start-agent.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/start-agent.sh"

[[ $branch =~ ^[a-z]+/[a-z0-9][a-z0-9._-]*$ ]] || die "branch must look like <type>/<slug>, e.g. fix/login-timeout"
# Whatever ends well there, CI can't say so: see ci-runs.sh of heel-watch. One that already runs can still go on.
[[ -n $again || $branch != try/* ]] || die "no topic can be called try/...: a push is tried on branches of that name, where CI never fails. Pick another type"
name=${branch//\//-}
[[ $name =~ ^[a-z][a-z0-9_-]{0,31}$ ]] || die "$name is too long for a herdr name (32 characters at most) or has other characters"
[[ $name != *-coord ]] || die "a name ending in -coord is a coordinator's, and $name would be taken for one: pick another slug"
path="$HOME/.herdr/worktrees/$repo/$name"

if [[ -n $again ]]; then
  if herdr agent get "$name" >/dev/null 2>&1; then die "a live herdr agent is already named $name"; fi
  [[ -d $path ]] || die "there is no worktree $path"
  session=$(turn_read "$(turn_file "$name" "$path")" '.session // empty')
  [[ -n $session ]] || die "nothing says which conversation was $name's: it was started before that was written down. Look in its pane"
  # It would go on in whatever folder that pane is in.
  in=$(herdr pane get "$again" 2>/dev/null | jq -r '.result.pane | .foreground_cwd // .cwd // empty') || in=""
  [[ -n $in && $(cd "$in" 2>/dev/null && pwd -P) == "$(cd "$path" && pwd -P)" ]] || die "pane $again is in ${in:-no folder that herdr knows}, not in $path. Nothing was started"
  choose_model lead "$given_model" "$given_effort"
  # herdr types the command there: only behind a prompt that is surely empty.
  # shellcheck source=bin/prompt.sh
  source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/prompt.sh"
  at_prompt "$(info "$again")" || die "something still runs in pane $again. Nothing was started"
  learn_prompt "$again" "$path" || true
  [[ -z $probe ]] || echo "pane $probe, opened to see how an empty prompt looks here, stays open, as something may be in it" >&2
  is_empty "$again" || die "something may be typed in pane $again, or it can't be told that nothing is: look there, and send it or delete it. Nothing was started"
  start_agent "$name" "$again" lead "$session"
  echo "lead $name: continued in pane $again, $path, permissions $mode, model $model_note. Prompt it to go on. Only one that had ended by itself in the middle of its work does without"
  exit 0
fi

if [[ -n $brief_file ]]; then
  brief=$(cat "$brief_file") || die "can't read the brief in $brief_file. Nothing was started"
  [[ $brief == *[![:space:]]* ]] || die "there is nothing in $brief_file, which should be the brief. Nothing was started"
fi

# What was kept of it, if it's queued. What is given now counts before that.
find_entry() { queued=$(read_queue | jq -c --arg branch "$branch" '.[] | select(.branch == $branch)'); }
find_entry
kept() { if [[ -n $queued ]]; then jq -r --arg key "$1" '.[$key] // ""' <<<"$queued"; fi; }
brief=${brief:-$(kept brief)} base=${base:-$(kept base)} setup=${setup:-$(kept setup)}
given_model=${given_model:-$(kept model)} given_effort=${given_effort:-$(kept effort)}
by=$(kept by)
[[ -z $by || $(started "${by%% *}") != "${by#* }" ]] || die "$branch is being started already"

# unsent: how its brief gets to a lead that runs without it, for whoever is told of an error.
by_hand=""
[[ -z $brief_file ]] || by_hand="This brief wasn't sent. If it needs it, once it's ready: herdr agent prompt $name \"\$(cat $(printf %q "$brief_file"))\""
unsent=$by_hand
[[ -z $queued || -z $brief ]] || unsent="$branch stays queued with its brief, which wasn't sent. Once $name is ready: start-lead.sh $branch${brief_file:+ --brief $(printf %q "$brief_file")}"

# A start that was cut off leaves the worktree, or also the lead: then this goes on from there.
lead_runs=false
lead_is() { our_agents | jq -r --arg name "$name" '.[] | select(.name == $name) | .agent_status'; }
if herdr agent get "$name" >/dev/null 2>&1; then
  [[ -n $queued ]] || die "a live herdr agent is already named $name${by_hand:+. $by_hand}"
  [[ -n $(lead_is) ]] || die "a live herdr agent is already named $name, in another project. $branch stays queued: start it once that one is gone"
  # That start can have sent the brief a moment ago.
  herdr agent wait "$name" --until working --until blocked --timeout "${WAIT_SENT_MS:-5000}" >/dev/null 2>&1 || true
  on_queue tidy_queue || die "can't read the queue. Nothing was sent to $name"
  find_entry
  if [[ -z $queued ]]; then
    echo "the lead $name runs, and has the brief that was queued. $branch isn't queued any more${by_hand:+. $by_hand}"
    exit
  fi
  case $(lead_is) in
    blocked) die "the lead $name waits for an answer: look at it with herdr agent read $name${unsent:+. $unsent}" ;;
    working) die "the lead $name works on something else${unsent:+. $unsent}. If it has all it needs by now: queue.sh drop $branch" ;;
  esac
  lead_runs=true
elif [[ -e $path ]] && ! is_ours "$path"; then
  die "$path is another project's, in a folder that is called $repo too. Nothing was started${queued:+, and $branch stays queued}: pick another slug, or start it once that one is gone"
fi
[[ -n $queued || ! -e $path ]] || die "$path already exists"
choose_model lead "$given_model" "$given_effort"

# take_place: keeps the topic in the queue, and marks it as being started if there's a place for it: one that is free,
# and that no other is queued for longer. Else it says what is in the way, and returns 3. Under the queue's lock, so that
# of several starts at once only as many find a place as there are. A coordinator's own worktree doesn't count.
# Returns 4 if it can't even be queued.
me="$$ $(started "$$")"
# shellcheck disable=SC2016  # the $names are jq's
take_place() {
  local entry ours names='[]' busy=0 before by="" why=""
  tidy_queue || return 1
  # Another start of the same topic can have come first since the look above.
  entry=$(read_queue | jq -c --arg branch "$branch" '.[] | select(.branch == $branch)') || return 1
  if [[ -n $entry ]]; then
    by=$(jq -r '.by // ""' <<<"$entry")
    if [[ -n $by && $(started "${by%% *}") == "${by#* }" ]]; then echo "$branch is being started already"; return 4; fi
    by=""
  elif [[ -e $path ]]; then echo "$path already exists"; return 4; fi
  if [[ -n $max ]]; then
    ours=$(topics "$here") && names=$(busy_names "$ours") && busy=$(jq length <<<"$names") || return 1
    # Those that are busy have their place already.
    before=$(read_queue | jq -r --arg branch "$branch" --argjson names "$names" '
      map(.branch) | .[:index($branch) // length] | map(select(gsub("/"; "-") as $name | $names | index($name) | not))[]') || return 1
    if (( busy >= max )); then why="$busy leads and workers are already busy, and the project allows $max at once (Busy at once: $max)"
    elif [[ -n $before ]] && (( busy + $(wc -l <<<"$before") >= max )); then
      why="${before%%$'\n'*} was queued first, and there's a place for it now: start-lead.sh ${before%%$'\n'*}. Only if the user wants this one before it: queue.sh first $branch"
    fi
  fi
  # A commit on its branch is what tells one that runs already.
  if [[ -n $why && -z $queued ]] && git show-ref --verify --quiet "refs/heads/$branch"; then
    echo "$why. It can't be queued, as there is a branch $branch already"; return 4
  fi
  [[ -n $why ]] || by=$me
  entry=$(jq -nc --arg branch "$branch" --arg brief "$brief" --arg base "$base" --arg setup "$setup" --arg model "$given_model" \
    --arg effort "$given_effort" --arg by "$by" --argjson at "$(date +%s)" '$ARGS.named') || return 1
  change_queue --argjson new "$entry" 'if any(.[]; .branch == $new.branch)
    then map(if .branch == $new.branch then . + ($new | del(.at) | with_entries(select(.value != "" or .key == "by"))) else . end)
    else . + [$new] end' || return 1
  [[ -n $why ]] || return 0
  echo "$why"
  return 3
}
# Without a limit, nothing is ever queued. One that was, before it was lifted, is taken off all the same.
max=$(busy_limit)
if [[ -n $max || -n $queued ]]; then
  code=0; why=$(on_queue take_place) || code=$?
  case $code in
    0) ;;
    4) die "$why" ;;
    3) if [[ -z $brief ]]; then
        die "$why. $branch is queued, but its brief isn't, and would be lost with your chat. Keep it now: start-lead.sh $branch --brief <file>"
      fi
      echo "queued $branch, with its brief: $why. wait-agent.sh and quiet.sh say when there's a place for it: then run start-lead.sh $branch"
      exit ;;
    *) die "can't keep $branch in the queue. Nothing was started" ;;
  esac
  # It stays queued until its lead has the brief, however this ends. One that was refused right here, not. Only this
  # start's own entry, never one that is another's by now.
  briefed=false cut_off=false
  leave() {
    if $briefed || { [[ -z $queued ]] && ! $cut_off; }; then
      # shellcheck disable=SC2016  # the $names are jq's
      on_queue change_queue --arg branch "$branch" --arg me "$me" 'map(select(.branch != $branch or .by != $me))' || true
    fi
  }
  trap leave EXIT
  trap 'cut_off=true; exit 1' HUP INT TERM
fi

# The herdr workspace of the main checkout, which new worktrees hang off. herdr
# knows it from `worktree list` even before `workspace list` shows it as git.
# If none is open, open one, without taking the focus.
main_checkout=$(dirname "$common")
workspace=$(herdr worktree list --cwd "$main_checkout" | jq -r '
  [.result.worktrees[] | select(.is_linked_worktree == false) | .open_workspace_id // empty][0] // empty')
if [[ -z $workspace ]]; then
  workspace=$(herdr workspace create --cwd "$main_checkout" --label "$repo" --no-focus | jq -er '.result.workspace.workspace_id') \
    || die "couldn't open a herdr workspace for the main checkout of $repo"
fi

git fetch --quiet origin
if [[ -z $base ]]; then
  base=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/main)
  base=${base#origin/}
fi

pane=""
if [[ ! -e $path ]]; then
  created=$(herdr worktree create --workspace "$workspace" --branch "$branch" --base "origin/$base" \
    --path "$path" --label "$name" --no-focus)
elif ! $lead_runs; then
  open=$(herdr workspace list | jq -r --arg path "$path" '[.result.workspaces[] | select(.worktree.checkout_path == $path) | .workspace_id][0] // empty')
  if [[ -n $open ]]; then
    pane=$(herdr pane list --workspace "$open" | jq -er '.result.panes[0].pane_id') || die "the worktree of $branch is open in herdr without a pane: close its workspace, and run this again"
  else created=$(herdr worktree open --cwd "$main_checkout" --branch "$branch" --label "$name" --no-focus); fi
fi
if [[ -n ${created:-} ]]; then
  pane=$(jq -er '.result.root_pane.pane_id' <<<"$created") || die "unexpected herdr reply: $created"
  # After general and the coordinator in herdr's sidebar.
  "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/order.sh" "$(jq -r '.result.workspace.workspace_id' <<<"$created")" || true
  # The lead's tab, beside those it opens for workers and terminals.
  { tab=$(jq -er '.result.tab.tab_id' <<<"$created") && herdr tab rename "$tab" lead >/dev/null; } \
    || echo "start-lead: couldn't name the first tab lead" >&2
fi

if [[ -n $setup ]] && ! $lead_runs; then
  # An install can print thousands of lines: they go to a file, not to the chat.
  log="$data/state/$repo.$name.setup.log"
  mkdir -p "$(dirname "$log")"
  if ! (cd "$path" && bash -c "$setup") >"$log" 2>&1; then
    tail -n 15 "$log" >&2
    unsent=""
    [[ -z $brief ]] || unsent=". The brief wasn't sent"
    if [[ -n $queued ]]; then unsent+=". $branch stays queued: once the setup can work, start-lead.sh $branch goes on from there"
    elif [[ -n $brief ]]; then unsent+=". To start it again, remove that worktree and the branch $branch first"; fi
    die "the setup failed in $path; the worktree is there, without a lead. All it printed: $log$unsent"
  fi
  rm -f "$log"
fi

if $lead_runs; then echo "lead $name runs already, as its start was cut off after that"
else
  start_agent "$name" "$pane" lead
  echo "lead $name: branch $branch from origin/$base, pane $pane, $path, permissions $mode, model $model_note"
fi
if [[ -n $brief ]]; then
  herdr agent prompt "$name" "$brief" >/dev/null || die "the lead $name runs, but didn't take its brief: look at it with herdr agent read $name. $unsent"
  # Noted at once, as this can be killed while it waits. Between the two, the lead's own record tells: see has_brief.
  briefed=true
  # shellcheck disable=SC2016  # the $names are jq's
  if [[ -n $max || -n $queued ]]; then
    on_queue change_queue --arg branch "$branch" --arg me "$me" 'map(if .branch == $branch and .by == $me then .sent = true else . end)' || true
  fi
  # Until it's at work: only then does it count as busy for the next start.
  herdr agent wait "$name" --until working --until blocked --timeout "${WAIT_START_MS:-30000}" >/dev/null 2>&1 || true
  echo "it has its brief: wait for it with wait-agent.sh $name"
fi
briefed=true
