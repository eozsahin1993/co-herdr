# shellcheck shell=bash
# shellcheck disable=SC2034,SC2154  # what it sets is for the script that sources it, which has set $data and $prompt_file
# Claude Code: all that co-herdr's scripts know about it, except its token logs
# (claude.rs) and the status line that saves the plan limits (dashboard/status-line.sh,
# a path that sessions already running have in their settings). Sourced by use_agent in
# load.sh. README.md here says what each function is for.

agent_name=Claude

# --- Starting ---

# agent_status_line <folder>: the settings with a status line that saves the plan limits, which
# Claude Code gives to nothing else, for a session started in that folder. $data is bin/installed.sh's.
agent_status_line() {
  local script="$data/dashboard/status-line.sh"
  { [[ -x $script ]] && "$script" --settings "$1"; } || echo '{}'
}

# The colors the user's own messages can have in the chat. Each is a Claude Code theme named
# co-herdr-<color>, in the only folder it takes them from. `theme` goes by herdr's theme: the
# panes' program writes that one, and an open report keeps it up to date. install.sh links the
# others there, from ../themes.
agent_message_colors="theme blue teal purple amber blue-light teal-light purple-light amber-light"
agent_has_color() { [[ -n $1 && $1 != *" "* && " $agent_message_colors " == *" $1 "* ]]; }
# agent_look <the project's Message color, or nothing>: the settings for it, with the replies
# wrapped narrower than the messages' background. {} if it's off, or can't be used: then it says
# why. A Claude Code that doesn't know these settings starts as usual.
agent_look() {
  if [[ -z $1 || $1 == off ]]; then echo '{}'; return; fi
  if ! agent_has_color "$1"; then
    echo "coh: Message color in the project's settings isn't off or one of ${agent_message_colors// /, }: $1. Going without" >&2
    echo '{}'; return
  fi
  if [[ $1 == theme ]]; then
    # shellcheck source=dashboard/binary.sh
    ( source "$agents_dir/../dashboard/binary.sh" && [[ -x $program ]] && "$program" theme claude ) >&2 || true
  fi
  if [[ ! -r $HOME/.claude/themes/co-herdr-$1.json ]]; then
    echo "coh: the message color $1 isn't installed, so going without: in a terminal, run co-herdr's install.sh again" >&2
    echo '{}'; return
  fi
  jq -nc --arg theme "custom:co-herdr-$1" '{theme: $theme, maxProseWidth: 90}'
}

# What the table of `coh settings` offers. Any other model can be typed there, and agent_check_model checks both.
agent_models="fable opus sonnet haiku"
agent_efforts="low medium high xhigh max"
# agent_runs_as <model, or nothing>: what a session in this folder would run as now, with that model or with none of its own,
# as the user has set up Claude Code: the model, a tab and the effort. Empty is what it doesn't say. Asked as in agent_check_model.
# shellcheck disable=SC2016  # the ` are Claude Code's
agent_runs_as() {
  local name=${1:-} effort="" short told now like='Current model: `([^`]+)`( \(effort: ([a-z]+)\))?'
  ask() { claude --safe-mode --no-session-persistence ${1:+--model "$1"} -p "$2" </dev/null 2>/dev/null || true; }
  if [[ -z $name && $(ask "" /model) =~ $like ]]; then
    name=${BASH_REMATCH[1]} effort=${BASH_REMATCH[3]:-}
    name=${name% \(default\)}  # what it says of its own default, with no model set
    # "Opus 5.6" is `opus` in short, but only if that is this one, and not a newer.
    short=$(tr '[:upper:]' '[:lower:]' <<<"${name%% *}")
    if [[ " $agent_models " == *" $short "* ]]; then
      now=$(ask "$short" /model)
      if [[ $now == *"Current model: \`$name\`"* || $now == *"Current model: \`$name (default)\`"* ]]; then name=$short; fi
    fi
  fi
  if [[ -z $effort ]]; then
    told=$(ask "${1:-}" '/effort status')
    # "Effort level: auto (currently medium)", or "Current effort level: high (some words)"
    if [[ $told != *"Effort isn't used on"* ]] && [[ $told =~ \(currently\ ([a-z]+)\) || $told =~ level:\ ([a-z]+) ]]; then effort=${BASH_REMATCH[1]}; fi
  fi
  unset -f ask
  printf '%s\t%s\n' "$name" "$effort"
}
# agent_check_model <model, or nothing> <effort, or nothing>: asks Claude Code itself what becomes of them, as
# levels and models change with its versions. That is quick and local: no prompt is sent, and none of the user's
# hooks or servers run. Prints what the user should know. Fails if it has no such effort: it would start on its
# default then, with a warning that nobody sees. One too old to say anything counts as fine.
agent_check_model() {
  local args=(--safe-mode --no-session-persistence) told now asked levels=""
  [[ -n $1$2 ]] || return 0
  [[ -z $1 ]] || args+=(--model "$1")
  [[ -z $2 ]] || args+=(--effort "$2")
  told=$(claude "${args[@]}" -p '/effort status' </dev/null 2>&1) || true
  if [[ $told == *"Unknown --effort value"* ]]; then
    [[ $told != *"Valid values: "* ]] || { levels=${told#*Valid values: }; levels=${levels%%.*}; }
    echo "Claude Code has no effort $2${levels:+, only $levels}"
    return 1
  fi
  if [[ $told == *"doesn't recognize the model"* ]]; then
    echo "Claude Code doesn't know the model $1, so it may not work. An effort alone is written like: default xhigh"
  fi
  [[ -n $2 ]] || return 0
  if [[ $told == *"Effort isn't used on"* ]]; then
    echo "${1:-the default model} has no effort levels, so the effort $2 does nothing"
    return 0
  fi
  # CLAUDE_CODE_EFFORT_LEVEL, in the shell or in a settings file, beats what a session is started with.
  now=$(sed -n 's/.*Current effort level: \([a-z]*\).*/\1/p' <<<"$told")
  asked=$(tr '[:upper:]' '[:lower:]' <<<"$2")
  [[ -z $now || $now == "$asked" || $asked == ultracode ]] \
    || echo "Claude Code would run at the effort $now, not $2: is CLAUDE_CODE_EFFORT_LEVEL set?"
}
# model_args <model, or nothing> <effort, or nothing>: adds them to $agent_args.
model_args() {
  [[ -z $1 ]] || agent_args+=(--model "$1")
  [[ -z $2 ]] || agent_args+=(--effort "$2")
}

# agent_topic_args lead|worker <permission mode> <model, or nothing> <effort, or nothing> <folder> <message color, or
# nothing> <the file for its turns>: how a lead or a worker is started, in $agent_args. The settings are for that session only, in one
# --settings: a file beside the one for its turns, so that herdr can start it with the same again after a restart (the
# coh-watch skill's hook.sh). A worker notifies nobody, and can't ask the user anything. That it's a worker is in there
# too, as herdr doesn't give its tab the variable again.
agent_topic_args() {
  local settings more='{}' hooks file start
  hooks=$(agent_hooks "${7:-}")
  if [[ $1 == worker ]]; then
    more='{
      "preferredNotifChannel": "notifications_disabled",
      "agentPushNotifEnabled": false,
      "inputNeededNotifEnabled": false,
      "permissions": {"deny": ["AskUserQuestion"]},
      "env": {"HERDR_COORD_WORKER": "1"}}'
  fi
  agent_args=(--permission-mode "$2")
  model_args "$3" "$4"
  settings=$(agent_status_line "$5" | jq -c --argjson more "$more" --argjson hooks "$hooks" --argjson look "$(agent_look "${6:-}")" '. * $more * $hooks + $look')
  if [[ -n ${7:-} ]] && mkdir -p "${7%/*}"; then
    file=${7%.json}.settings.json
    start=$(jq -nc '["claude", "--resume", "<conversation>"] + $ARGS.positional' --args -- "${agent_args[@]}" --settings "$file")
    if (umask 077; jq -c --arg start "$start" '.env.TURN_START = $start' <<<"$settings" >"$file"); then settings=$file; fi
  fi
  agent_args+=(--settings "$settings")
}
# agent_clean_env: takes out of the environment what is meant for the coordinator that runs
# this, not for whom it starts: compacting early.
agent_clean_env() { unset CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS CLAUDE_CODE_AUTO_COMPACT_WINDOW; }

# --- Its screen ---

# agent_shows_background_job: whether the Claude Code screen on stdin shows a
# background job still running: an agent can be idle while its long job runs.
# Only what's below the input box counts, as in
# "auto mode on · 1 shell · ↓ to manage", with or without empty lines before it.
# The same words higher up may be a test, a diff, or an earlier turn's "done"
# line, long out of date. In doubt it says yes, as a missed job can get its
# worktree removed: with nothing below an input box, the whole screen counts.
agent_shows_background_job() {
  awk '
    { screen = screen $0 "\n" }
    index($0, "──────────") == 1 { footer = ""; text = 0; next }
    { footer = footer $0 "\n" }
    /[^[:space:]]/ { text = 1 }
    END { printf "%s", text ? footer : screen }' |
    grep -E '(^ *|· |, )[0-9]+ (shell|monitor|MCP task|background)' >/dev/null
}

# agent_question: the options of the question that the screen on stdin shows. Fails if it
# shows none, such as an approval. A question's last lines say "Enter to select ·
# ↑/↓ to navigate · Esc to cancel".
agent_question() {
  local screen footer
  screen=$(cat)
  footer=$(grep '[^[:space:]]' <<<"$screen" | tail -n 12 | tr -s '[:space:]' ' ')
  grep -qi 'enter to select' <<<"$footer" || return 1
  ! grep -qiE 'do you want to proceed|tab to amend' <<<"$footer" || return 1
  grep -E '^[^0-9]*[0-9]+\. ' <<<"$screen" | sed 's/^[^0-9]*//'
}
agent_close_question=esc  # the key that closes a question without an answer

# --- Coordinators and general sessions ---

# agent_logged_out: whether it says that nobody is logged in: it would then only show its login
# screen, which herdr takes for a session that is ready. One too old to say counts as logged in.
agent_logged_out() { [[ $(claude auth status --json </dev/null 2>/dev/null | jq -r .loggedIn 2>/dev/null) == false ]]; }

# What it knows of the user and their folders: Claude Code's own file, and it may change.
agent_notes() { jq -r --arg dir "${1:-}" "$2 // empty" "${CLAUDE_CONFIG_DIR:-$HOME}/.claude.json" 2>/dev/null; }
# shellcheck disable=SC2016  # the $dir in these is jq's
agent_knows_folder() { [[ $(agent_notes "$1" '.projects[$dir].hasTrustDialogAccepted') == true ]]; }
# shellcheck disable=SC2016
agent_last_run() { agent_notes "$1" '.projects[$dir].lastSessionId'; }
# agent_meet <folder>: has it ask the user, in this terminal, what only they can answer: the login, and
# whether they trust the folder. Then it closes. Fails without a yes to that.
agent_meet() {
  local used before
  used=$(agent_notes "" .hasCompletedOnboarding)
  if agent_logged_out && [[ $used == true ]]; then
    printf "\nYou aren't logged in to Claude yet. This is Claude Code's own login.\n\n"
    claude auth login || return 1
  fi
  if agent_knows_folder "$1"; then return 0; fi
  if [[ $used == true ]]; then
    printf "\nClaude Code asks whether you trust this folder. Choose with the arrow keys, then press Enter.\n\n"
  else printf "\nClaude Code is new here, and asks a few things first. Choose with the arrow keys, then press Enter.\n\n"; fi
  before=$(agent_last_run "$1")
  # With /exit as its first prompt, it closes by itself.
  (cd "$1" && claude /exit) || return 1
  echo
  ! agent_logged_out || return 1
  # After Esc at the question it says that all is well too. A yes is noted down. In a folder below one they
  # trust it may ask nothing: then it's enough that it ran.
  agent_knows_folder "$1" || [[ $(agent_last_run "$1") != "$before" ]]
}

agent_least_compact=100000  # the fewest tokens it takes as the size to compact at
# What a coordinator goes without, as its context starts with all of it: tools and
# subagents its role never uses, artifacts, and the descriptions of Claude Code's and
# claude.ai's own skills. Those stay listed by name, so they still work when asked for.
# deny takes a tool out completely, for the coordinator's subagents too.
agent_lighter='{
  "enableArtifact": false,
  "permissions": {"deny": ["Workflow", "ReportFindings", "ScheduleWakeup",
    "Agent(claude-code-guide)", "Agent(statusline-setup)", "Agent(Plan)"]},
  "skillOverrides": (["claude-api", "claude-approvals", "claude-in-chrome", "code-review", "dataviz",
    "eval-builder", "fewer-permission-prompts", "init", "keybindings-help", "loop", "plugin-authoring",
    "run", "schedule", "security-review", "ship-local", "simplify", "steward", "update-config", "workflow-authoring"]
    + (["android-widget-builder", "built-in-browser", "chrome-browser", "computer-use", "deep-research",
    "docs", "docx", "google-workspace", "import-memory", "iphone-widget-builder", "morning", "pdf", "pptx",
    "skill-creator", "xlsx"] | map("anthropic-skills:" + .)) | map({(.): "name-only"}) | add)
}'
# agent_hooks [<the file for its turns>]: the one hook that a session gets, besides the coordinator's guard: the coh-watch
# skill's hook.sh. It ends a review with what the reviewer said, which COH_REVIEW_HOOK tells review.sh, and, for a lead or
# a worker, writes down its turns in that file. An event that a Claude Code doesn't know is skipped.
agent_hooks() {
  jq -nc --arg command "${agents_dir%/*}/skills/coh-watch/hook.sh" --arg turns "${1:-}" --arg restarted "$agent_restarted" '[{type: "command", command: ($command | @sh), timeout: 20}] as $hook
    | {env: ({COH_REVIEW_HOOK: "1"} + if $turns == "" then {} else {TURN_FILE: $turns} end),
      hooks: ((["SubagentStop", "Stop", "StopFailure", "Interrupt", "SessionEnd"] + if $turns == "" then [] else ["UserPromptSubmit"] end
        | map({(.): [{hooks: $hook}]}) | add) + {PostToolUse: [{matcher: (if $turns == "" then "TaskStop" else "TaskStop|AskUserQuestion" end), hooks: $hook}]}
        # The second runs beside the session, and wakes it if it was cut off.
        + if $turns == "" then {} else {SessionStart: [{hooks: ($hook + [{type: "command", command: "\($command | @sh) begun", timeout: 60, asyncRewake: true, rewakeSummary: $restarted}])}]} end)}'
}
# What the user sees in the chat where one goes on after a restart: without it that says "Stop hook feedback".
agent_restarted="co-herdr: herdr was restarted, so this goes on"
# agent_tells <name in herdr>: the hook by which a coordinator or a general session tells herdr how to start it again after a
# restart, and that sees to the rest then. The same as a lead's, but its command reads the settings of that moment.
agent_tells() {
  jq -nc --arg command "${agents_dir%/*}/skills/coh-watch/hook.sh" --arg who "$1" --arg restarted "$agent_restarted" '[{type: "command", command: ($command | @sh), timeout: 20}] as $hook
    | {env: {TURN_START: (["coh", "resume", $who, "--back", "<conversation>"] | tojson)},
      hooks: {Stop: [{hooks: $hook}], SessionStart: [{hooks: [{type: "command", command: "\($command | @sh) begun", timeout: 180, asyncRewake: true, rewakeSummary: $restarted}]}]}}'
}
# agent_guard: the hooks that hold a coordinator, and its subagents, to its role: bin/guard.sh
# refuses changes to files, commits and pushes. The user's own hooks run beside them.
agent_guard() {
  jq -nc --arg command "${agents_dir%/*}/bin/guard.sh" '[{type: "command", command: ($command | @sh), timeout: 10}] as $guard
    | {hooks: {PreToolUse: [{matcher: "Bash|Monitor|Edit|Write|NotebookEdit", hooks: $guard}], UserPromptSubmit: [{hooks: $guard}]}}'
}
# agent_coordinator_args <name> <folder> <permission mode> <compact at, or nothing> <message color, or nothing>
# <model, or nothing> <effort, or nothing> <name in herdr>: how its Claude is started, in $agent_args.
agent_coordinator_args() {
  # For this session only, in one --settings: what it goes without, the guard, a status line that saves
  # the plan limits, which Claude Code gives to nothing else, and, only if the project says,
  # the color of the user's messages, and when to compact, also while idle. That beats the user's own /autocompact, which
  # decides otherwise, as it does for leads, workers and general.
  local status_line
  status_line=$(agent_status_line "$2")
  agent_args=(--remote-control "$1" --name "$1" --permission-mode "$3" --append-system-prompt-file "$prompt_file"
    --settings "$(jq -c --arg at "${4:-}" --argjson look "$(agent_look "${5:-}")" --argjson guard "$(agent_guard)" --argjson hooks "$(agent_hooks)" --argjson tells "$(agent_tells "$8")" \
      "(. + $agent_lighter"' + $guard * $tells * $hooks + $look) * if $at == "" then {} else {autoCompactWindow: ($at | tonumber), env: {CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS: $at}} end' <<<"$status_line")")
  model_args "${6:-}" "${7:-}"
}
# agent_general_args <name> <its coordinator's name> <permission mode> <default branch, or nothing outside a repo> <message color, or nothing>: the same for a general session.
agent_general_args() {
  local update=""
  [[ -z ${4:-} ]] || update=" You run in your own worktree, which falls behind: before you answer about the code, bring it up to date by running: git fetch -q && git merge --ff-only origin/$4."
  agent_args=(--remote-control "$1" --name "$1" --permission-mode "$3" --append-system-prompt
    "You are the general session for $2, for the user's questions and research from the phone: about the project or not. Answer and look things up yourself.$update Don't change the project's files: anything to build or fix goes to the coordinator, the Claude session named $2, which you reach with ListAgents and SendMessage. Keep replies short.")
  agent_args+=(--settings "$(agent_tells "$2-general" | jq -c --argjson look "$(agent_look "${5:-}")" '. + $look')")
}

# --- Continuing one after a restart ---
# The file names and the few records read under ~/.claude/projects and
# ~/.claude/sessions are Claude Code's own and may change: then nothing is found.

agent_resume_args=(--resume)  # and the conversation's id
# What herdr types to continue one, and what Claude Code says if there is none.
agent_resume_command() { echo "claude --resume $1"; }
agent_found_nothing() { echo "No conversation found with session ID: $1"; }
# agent_become <argument>...: runs it in place of the script that calls this, in the same process.
agent_become() { exec claude "$@"; }
# agent_transcript <id>: the file with that conversation.
agent_transcript() { find "$HOME/.claude/projects" -mindepth 2 -maxdepth 2 -name "$1.jsonl" 2>/dev/null | head -1; }
# agent_pulls <id>: the pull requests that were opened or worked with in that conversation, as Claude Code notes them there, also
# some whose address was only printed. A line each: owner/repo and the number.
agent_pulls() {
  local file; file=$(agent_transcript "$1")
  [[ -z $file ]] || { grep '^{"type":"pr-link"' "$file" || true; } | jq -r 'select(.prRepository and .prNumber) | "\(.prRepository) \(.prNumber)"' 2>/dev/null | sort -u
}
# agent_titles <transcript>: the names the conversation was given, oldest first.
agent_titles() { grep '^{"type":"custom-title"' "$1" | jq -r '.customTitle // empty' 2>/dev/null; }
# agent_folder_of <transcript>: where the conversation was started. Claude resumes it only there.
agent_folder_of() { jq -rn 'first(inputs | .cwd // empty)' "$1" 2>/dev/null; }
# agent_is_ours <transcript> <name in herdr>: whether the conversation ever had that name. On the
# phone, web-coord is web, or web-coord if it was started by that name.
agent_is_ours() { agent_titles "$1" | grep -Fx -e "$2" -e "${2%-coord}" >/dev/null; }

# agent_latest <folder> <name in herdr>: the id of the latest conversation of that name there.
agent_latest() {
  local key file
  key=${1//[^A-Za-z0-9]/-}
  # shellcheck disable=SC2012  # by time, and Claude Code picks these names
  while IFS= read -r file; do
    if [[ $(agent_folder_of "$file") == "$1" ]] && agent_is_ours "$file" "$2"; then basename "$file" .jsonl; return; fi
  done < <(ls -t "$HOME/.claude/projects/${key:0:200}"*/*.jsonl 2>/dev/null)
}

# agent_has_typed: whether the input box of the screen on stdin, read with its colors, holds text of the user's that
# isn't sent yet. The box is what's between the last two lines. What they type has no color, and Claude's own hints do.
agent_has_typed() {
  tr -d '\r' | awk '
    { plain = $0; gsub(/\033\[[0-9;:]*m/, "", plain) }
    index(plain, "──────────") == 1 { box = text; text = ""; next }
    { gsub(/\033\[(0|22|39)?(;(0|22|39))*m/, "\001"); gsub(/\033\[[0-9;:]*m[^\001]*/, ""); gsub(/\001/, ""); text = text $0 }
    END { gsub(/❯|\302\240/, "", box); exit box !~ /[^[:space:]]/ }'
}

# agent_was_told <folder> <since> <text>: whether a session in that folder was given the text, at that time or later. Claude
# Code writes a message down when its turn begins, or when it waits for one to end. Blanks don't count, as pasting changes them.
agent_was_told() {
  local folder key file text
  folder=$(cd -P "$1" 2>/dev/null && pwd) || folder=$1
  key=${folder//[^A-Za-z0-9]/-}
  text=$(LC_ALL=C tr -d '\001-\040\177' <<<"$3")
  [[ -n $text ]] || return 1
  for file in "$HOME/.claude/projects/${key:0:200}"*/*.jsonl; do
    [[ -e $file ]] || continue
    # shellcheck disable=SC2016  # the $names are jq's
    if { grep -E '"type": ?"(user|attachment)"' "$file" || true; } | jq -Rr --arg folder "$folder" --argjson since "$2" '(fromjson | select(.cwd == $folder)
        | select((.timestamp | sub("\\.[0-9]+Z$"; "Z") | fromdateiso8601) >= $since)
        | if .type == "user" then .message.content else .attachment.prompt end
        | if type == "array" then map(.text? // "") | join("") else strings end | split("\n") | join(""))?' \
      | LC_ALL=C tr -d '\001-\011\013-\040\177' | LC_ALL=C grep -F -f <(printf '%s\n' "$text") >/dev/null; then return 0; fi
  done
  return 1
}

# agent_process <info>: the Claude process in front there, as {pid, argv, cwd}, or nothing. Not one that only answers something
# and ends (-p), as when a script asks it about an effort.
agent_process() {
  jq -c '.foreground_process_group_id as $group
    | [.foreground_processes[]? | {pid, cwd, argv: (.argv // ((.cmdline // "") | split(" ")))}
       | select(any(.argv[:2][]; split("/")[-1] == "claude") and (.argv | index("-p") | not))]
    | (map(select(.pid == $group)) + .)[0] // empty' <<<"$1"
}
# agent_is_complete <process>: whether it was started as a coordinator or general session, with all its options.
agent_is_complete() { jq -e '.argv | index("--remote-control") and (index("--append-system-prompt-file") or index("--append-system-prompt"))' <<<"$1" >/dev/null; }
# agent_session_of <pid>: the id of the conversation that process has open, or nothing.
agent_session_of() { jq -r '.sessionId // empty' "$HOME/.claude/sessions/$1.json" 2>/dev/null || true; }
# agent_open_elsewhere <id> <pane> <pid, or nothing>: whether another live Claude has that conversation.
agent_open_elsewhere() {
  local file pid
  herdr pane list | jq -e --arg id "$1" --arg pane "$2" \
    'any(.result.panes[]; .pane_id != $pane and .agent == "claude" and .agent_session.value == $id)' >/dev/null && return
  for file in "$HOME"/.claude/sessions/*.json; do
    pid=$(jq -r --arg id "$1" 'select(.sessionId == $id) | .pid' "$file" 2>/dev/null) || continue
    [[ -n $pid && $pid != "$3" ]] || continue
    # A file can outlive its process, and another program then gets the number.
    if [[ $(ps -p "$pid" -o args= 2>/dev/null) == *claude* ]]; then return 0; fi
  done
  return 1
}
