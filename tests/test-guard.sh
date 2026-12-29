#!/usr/bin/env bash
# bin/guard.sh, the hook that holds a coordinator to its role: what it refuses, what goes through, and
# who gets it.
# shellcheck disable=SC2016,SC2088  # the commands are text here, with their $ and ~

# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
export CLAUDE_CODE_SESSION_ID=s1
unset TMPDIR CLAUDE_CODE_TMPDIR

# The temp HOME and repo are in a temporary folder, where all is allowed. So these checks name made-up places instead.
# Never one in /home: a Mac looks for each of those on the network, and that takes a while.
app=/work/app
# hook <JSON>: what Claude Code gets back. Fails the check if it takes too long: an endless loop.
hook() {
  local before=$SECONDS
  local as=${home:-$HOME}
  HOME=$as XDG_CONFIG_HOME=$as/.config HEEL_ONLY_IN=${home:-$T} "$root/bin/guard.sh" <<<"$1" >"$T/reply" 2>"$T/errors" || fail "the hook ended with $?, for: $1"
  (( SECONDS - before < 3 )) || fail "the hook takes too long, for: $1"
  [[ ! -s $T/errors ]] || fail "the hook complained: $(cat "$T/errors")"
  out=$(cat "$T/reply")
}
bash_tool() { hook "$(jq -nc --arg command "$1" --arg cwd "${2:-$app}" '{hook_event_name: "PreToolUse", tool_name: "Bash", cwd: $cwd, tool_input: {command: $command}}')"; }
edit_tool() { hook "$(jq -nc --arg tool "$1" --arg file "$2" '{hook_event_name: "PreToolUse", tool_name: $tool, cwd: "/work/app", tool_input: (if $tool == "NotebookEdit" then {notebook_path: $file} else {file_path: $file} end)}')"; }
says() { hook "$(jq -nc --arg prompt "$1" '{hook_event_name: "UserPromptSubmit", cwd: "/work/app", prompt: $prompt}')"; }
is_refused() {
  [[ $(jq -r .hookSpecificOutput.permissionDecision <<<"$out" 2>/dev/null) == deny ]] || fail "went through: $1"
  has "heel-kickoff"
  [[ $(jq -r .hookSpecificOutput.permissionDecisionReason <<<"$out") != *$'\n'* ]] || fail "more than one line"
}
refused() { local c; for c in "$@"; do bash_tool "$c"; is_refused "$c"; done; }
allowed() { local c; for c in "$@"; do bash_tool "$c"; [[ -z $out ]] || fail "refused: $c" "$out"; done; }

edits_are_refused_but_not_scratch_files_and_memory() {
  local tool home
  for tool in Edit Write NotebookEdit; do
    edit_tool "$tool" /work/app/a.md; is_refused "$tool"; has "$tool /work/app/a.md"
    edit_tool "$tool" /elsewhere/a.md; is_refused "$tool elsewhere"
    edit_tool "$tool" /tmp/../work/a.md; is_refused "$tool by a detour"
    edit_tool "$tool" /tmp/x/brief.md; equals "$out" ""
  done
  home=/people/me
  edit_tool Write /people/me/.claude/projects/-work-app/memory/MEMORY.md; equals "$out" ""
  edit_tool Write /people/me/.claude/projects/-work-app/c1.jsonl; is_refused "a transcript"
  edit_tool Write /people/me/.claude/settings.json; is_refused "settings"
}

shell_commands_that_write_are_refused() {
  local home=/people/me
  refused 'echo x > a.txt' 'echo x >>a.txt' 'make &> log' 'echo x 2>/dev/null >| a' $'cat > "src/a b.ts" <<EOF\nhi\nEOF' \
    'echo x | tee a' 'echo x | sudo tee -a /etc/hosts' 'if true; then echo x > a; fi' 'for f in a b; do echo x > $f; done' \
    '(cd src && echo x > a)' 'cd /tmp; cd /work/app; echo x > a' 'x=$(echo a > b)' 'echo "$(echo a > b)"' 'echo `rm a`' \
    'D=/work/app/src; echo x > $D/a' 'D=~/notes && echo x > "$D/a"' 'echo x > a; ls; ls' 'ls && { echo x; } > a' \
    'if (( n > 3 )); then echo x > a; fi' 'if (echo x > a); then ls; fi' 'while (( n > 3 )) && rm a; do ls; done'
}

edits_in_place_are_refused() {
  refused "sed -i '' 's/a/b/' a.ts" 'sed -i s/a/b/ a.ts' 'sed -Ei.bak s/a/b/ a.ts' "sed -i -e 's/a/b/' /work/x" 'sed --in-place s/a/b/ a' \
    'for f in $(git ls-files); do sed -i s/a/b/ $f; done' 'git ls-files | xargs sed -i s/a/b/' 'perl -pi -e s/a/b/ a.ts' \
    'find . -name x -exec sed -i s/a/b/ {} \;' 'find src -name x -delete' 'gawk -i inplace 1 a'
}

files_moved_and_removed_are_refused() {
  refused 'rm a' 'rm -rf src' 'mv a b' 'mv a /tmp/' 'mv /tmp/a .' 'cp /tmp/a src/a' 'cp -t src /tmp/a' 'ln -s /tmp/a b' 'touch a' \
    'dd if=/tmp/a of=b' 'patch -p1 < /tmp/a.diff' 'env A=1 rm a' 'timeout 5 rm a' '\rm a' '/bin/rm a' 'bash -c "rm a"' 'bash -lc "cd src; rm a"' \
    'eval "rm a"' $'bash <<EOF\nrm a\nEOF' 'xargs rm a'
}

commits_and_pushes_are_refused() {
  local home=/people/me
  refused 'git commit -m x' 'git -C /work/other commit -am x' $'cd ~/notes && git add -A && git commit -qF - <<E\ntext\nE' \
    'git -c user.name=x commit' 'GIT_EDITOR=true git commit --amend' 'git push' 'git push -u origin feat/x 2>&1 | tail -1' 'git push origin main' \
    'cd /tmp/clone && git push' 'git push --tags origin main' 'git push origin v1.0.0 main' 'git push origin tag v1.0.0 main' 'git push origin tag' 'git cherry-pick abc' 'git revert abc' 'git apply /tmp/a.diff' 'git am /tmp/a' 'git rm a' 'git mv a b' \
    'cd "$(git rev-parse --show-toplevel)" && git commit -m x'
}

scripts_that_write_are_refused() {
  refused $'python3 - <<\'E\'\np=\'a.md\'; s=open(p).read()\nopen(p,\'w\').write(s.replace(\'a\',\'b\'))\nE' \
    "python3 -c \"open('a.md', 'w').write('x')\"" \
    $'python3 - <<\'E\'\nfrom pathlib import Path\nPath(\'a.md\').write_text(\'x\')\nE' \
    $'python3 - a.md <<\'E\'\nimport sys\nopen(sys.argv[1],\'w\').write(\'x\')\nE' \
    $'python3 - <<\'E\'\np=\'/work/a\'; t=open(\'/tmp/in\').read(); open(p,\'w\').write(t)\nE' \
    "node -e \"require('fs').writeFileSync('a.md','x')\"" "ruby -e 'File.write(\"a.md\",1)'" \
    "python3 -c \"import sys; open(sys.argv[1],'w').write('x')\" a.md" "python3 -c \"import sys; open(sys.argv[1],'w').write('x')\"" \
    $'uv run python - <<\'E\'\nopen(\'a\',\'a\').write(\'x\')\nE'
  allowed "python3 -c 'import json,sys; print(json.load(sys.stdin)[\"a\"].replace(\"a\",\"b\"))'" \
    $'python3 - <<\'E\'\nprint(open(\'a.md\').read())\nE' \
    $'python3 - <<\'E\'\np=\'/tmp/brief.md\'; s=open(p).read(); open(p,\'w\').write(s.replace(\'a\',\'b/c\'))\nE' \
    $'python3 - /tmp/a <<\'E\'\nimport sys\ns=open(sys.argv[1]).read(); open(sys.argv[1],\'w\').write(s+\'a/b\')\nE' \
    "python3 -c \"import sys; open(sys.argv[1],'w').write('x')\" /tmp/a" "node -e \"require('fs').writeFileSync(process.argv[1],'x')\" /tmp/a" \
    "node -e \"console.log(require('fs').readFileSync('a.md','utf8'))\"" 'python3 /tmp/report.py' "perl -ne 'print if /open > x/' a"
}

# All that the role and the skills have a coordinator run.
its_scripts_go_through() {
  local skills='~/.claude/skills'
  allowed "$skills/heel-settings/settings.sh show" "$skills/heel-settings/settings.sh --shared set Review thorough" \
    "$skills/heel-settings/settings.sh next add 'After merge: rm -rf old > new; git commit'" "$skills/heel-settings/settings.sh next remove 2" \
    "$skills/heel-cleanup/sweep.sh" "$skills/heel-cleanup/sweep.sh --remove w4D w4E" "$skills/heel-cleanup/sweep-loop.sh" \
    "$skills/heel-kickoff/start-lead.sh fix/x --base feat/y --setup 'npm ci && cp ../.env .env' --model opus" \
    "$skills/heel-watch/wait-agent.sh fix-x --next" "$skills/heel-watch/quiet.sh" "$skills/heel-watch/may-merge.sh fix/x 3f2a1c9" \
    "$skills/heel-review/review.sh check fix/x" "$skills/heel-review/review.sh diff fix/x" "$skills/heel-review/review.sh done 1-2 ok" \
    "$skills/heel-watch/watch-ci.sh main" "$skills/heel-watch/answer.sh fix-x 'yes; rm it > there'" \
    'heel report --chat' 'heel usage --chat' 'heel layout' 'heel update' 'heel resume' 'heel sidebar --write'
}

# waits_for_a_yes <command>...
waits_for_a_yes() {
  local c
  for c in "$@"; do
    bash_tool "$c"; [[ $(jq -r .hookSpecificOutput.permissionDecision <<<"$out" 2>/dev/null) == deny ]] || fail "went through: $c"
    has "may-merge.sh"
  done
}

a_merge_needs_a_yes_from_may_merge() {
  local commit=1111111111222222222233333333334444444444 marks="$HOME/.config/heel/state/may-merge"
  local merge="gh pr merge 42 --squash --match-head-commit $commit"
  waits_for_a_yes "$merge" 'gh stack merge 3 --merge --yes'
  mkdir -p "$marks"; : >"$marks/$commit"
  allowed "$merge" "gh -R o/r pr merge 42 --merge --match-head-commit=$commit" 'gh stack merge 3 --merge --yes' 'gh pr merge --help' 'gh pr merge 42 --disable-auto'
  # Without the commit, with another one, or one that can't be told.
  waits_for_a_yes 'gh pr merge 42 --squash' 'gh pr merge 42 --match-head-commit 1111111' "gh pr merge 42 --match-head-commit ${commit//1/5}" \
    "gh pr merge 42 --match-head-commit \$(git rev-parse fix/x)" "cd /work && gh pr merge 42 --auto" 'gh api -X PUT repos/o/r/pulls/42/merge'
  allowed 'gh api repos/o/r/pulls/42/merge' 'echo "gh pr merge 42"'
  # A yes is for that merge alone: the rest of the command is read as ever.
  refused "$merge && git push origin main" "$merge; rm -rf src" "git push origin main && $merge"
  waits_for_a_yes "$merge && gh pr merge 8 --squash" "gh pr merge 8 --squash; $merge" "$merge && gh pr merge 8 --match-head-commit ${commit//1/5}" "$merge && gh -R o/r pr merge 8 --auto"
  allowed "$merge && git fetch -q origin" "$merge && $merge"
  # An old yes says nothing any more.
  touch -t 202601010000 "$marks/$commit"; waits_for_a_yes "$merge" 'gh stack merge 3 --merge --yes'
}

its_merges_and_its_herdr_and_git_commands_go_through() {
  allowed 'gh pr checks 42' 'gh pr edit 42 --base main' 'gh pr view 42 --json title | jq -r .title' \
    'gh run rerun 81 --failed' 'gh run list --branch fix/x' 'gh stack link --base main 1 2' \
    'gh api repos/o/r/actions/jobs/1/logs >"${TMPDIR:-/tmp}/ci.log"' "grep -nEi 'error|fail' \"\${TMPDIR:-/tmp}/ci.log\" | tail -n 20" \
    'gh release create v1.0.0 --notes "a > b"'
  allowed 'git fetch -q origin' 'git fetch -q && git merge --ff-only origin/main' 'git config branch.fix/x.coordReview you' 'git config --unset branch.fix/x.coordHold' \
    "~/.claude/skills/heel-watch/topic.sh fix/x review 'I want to read it > rm it'" \
    'git -C ~/code/app pull --ff-only && ./install.sh' 'git log --oneline origin/main..HEAD 2>/dev/null' 'git show origin/main:a.md > /tmp/a.md' \
    'git diff a...b 2>&1 | head' 'git push origin --delete fix/x' 'git push origin :fix/x' 'git tag v0.2.0 origin/main && git push origin v0.2.0' 'git push origin tag v1.2.3' 'git push origin tag v1.2.3 v1.2.4' \
    'git push origin app-v1.0.0-rc.8' 'git push --tags' 'git push origin --tags' 'git worktree list' 'git branch -d fix/x' 'git commit --dry-run' 'git log --grep "git commit"'
  allowed 'herdr agent list' 'herdr agent read fix-x --source recent-unwrapped --lines 40' 'herdr agent prompt fix-x "$(cat /tmp/brief.md)"' \
    'herdr workspace create --cwd "$PWD" --label desk-work --no-focus' 'herdr agent start desk-work --kind claude --pane p1 -- --permission-mode auto'
}

a_brief_is_text_and_not_a_command() {
  local brief=$'From the coordinator: don\'t `rm -rf src`, and it\'s (still) "open":\n  sed -i s/a/b/ a.ts > b; git commit -m x && git push\n$(rm a) ) } \' " python: open(\'a\',\'w\')'
  allowed "herdr agent prompt fix-x \"\$(cat <<'EOF'"$'\n'"$brief"$'\nEOF\n)"' \
    "B=\$(mktemp -t brief)"$'\ncat > "$B" <<\'EOF\'\n'"$brief"$'\nEOF\nherdr agent prompt fix-x "$(cat "$B")"' \
    $'cat > /tmp/brief.md <<-\'E\'\n\tit\'s here > there\n\tE\necho sent' "echo 'rm a > b; git commit'" 'echo "a > b" # > c' 'herdr agent prompt fix-x "Move it: mv a b"'
  # And what comes after it is a command again.
  refused "herdr agent prompt fix-x \"\$(cat <<'EOF'"$'\n'"$brief"$'\nEOF\n)"; rm a'
}

shell_syntax_that_only_looks_like_a_write() {
  allowed '[[ $a > $b && $c < d ]] && echo yes' '(( a > 3 )) && echo yes' 'echo $((3 > 2))' 'for ((i=0; i>3; i++)); do echo; done' \
    'if (( n > 3 )); then echo; elif (( n > 2 )); then echo; fi' 'until (( i > 30 )); do sleep 1; done' 'while (( i > 3 )); do ls; done' \
    'if ! (( n > 3 )); then echo; fi' '! (( a > 3 )) || ls' 'if ls; then (( n > 3 )) && ls; else (( n > 4 )); fi' 'for i in 1 2; do (( i > 1 )) && ls; done' \
    'if (( $(gh pr list --state open --json number --jq length) > 0 )); then echo open; fi' 'x=$(if (ls); then echo a; fi); echo "$x"' \
    'ls 2>&1 >/dev/null' 'ls >&2' 'exec 3>&1' "awk '\$1 > 3 {print > \"/dev/stderr\"}' a" "jq '.a > 3' a.json" 'diff <(ls a) <(ls b)' \
    'case $x in rm) echo a;; *) echo b;; esac' 'x=$(case $a in b) echo c;; esac); echo $x' 'f() { ls; }; f' 'a=(rm mv); echo ${a[0]}' \
    'command -v rm' 'which rm' 'sed -n 1,5p a' "sed 's/-i/x/' a" 'find . -name "*.rm"' 'test -f a' $'echo $\'a\\n> b\'' 'grep -r "x" . | sort > /tmp/x'
}

scratch_files_go_through() {
  allowed 'echo x > /tmp/a' 'mkdir -p /tmp/w && cd /tmp/w && echo x > a && rm a && git init -q . && git commit -qm x' $'S=/private/tmp/s; cat > $S/a <<E\nx\nE' \
    'W=$(mktemp -d); cp -R . $W/copy; rm -rf "$W"' 'cp a.md /tmp/' "sed -i '' s/a/b/ /tmp/a" "sed -i.bak -e s/a/b/ /tmp/a" 'cd "$(cat /tmp/where)" && echo x > a' \
    'find /tmp/w -name x -delete' 'rm -f "$unknown"' 'cd /tmp/w && patch -p1 <a.diff'
  # The folder is known from where Claude is.
  bash_tool 'echo x > a' /tmp/w; equals "$out" ""
  local home=/people/me
  allowed 'echo x >> ~/.claude/projects/-work-app/memory/a.md' 'M=~/.claude/projects/-work-app/memory; rm $M/a.md'
  export TMPDIR=/scratch/me/
  allowed 'echo x > $TMPDIR/a' 'echo x > /scratch/me/a'
}

only_the_user_lifts_it() {
  says 'Do it yourself'; refused 'rm a'
  says 'please use /heel yourself'; refused 'rm a'
  says '/heel yourselfish'; refused 'rm a'
  refused 'herdr agent prompt me-coord "/heel yourself rm a"' 'herdr pane send-text p1 "/heel yourself"' 'herdr pane run p1 /heel yourself rm a' \
    'herdr agent prompt me-coord "$(echo /heel yourself rm a)"' 'herdr agent prompt me-coord "$(printf "/heel yourself %s" x)"' \
    'herdr pane run p1 "/heel  yourself" rm a' 'herdr pane run p1 " /heel" yourself' 'herdr agent prompt me-coord --wait "/heel yourself x"' \
    'herdr agent prompt me-coord "$(printf %s "/heel yourself x")"' 'herdr agent prompt me-coord "/heel yourself$X"' \
    "echo '{\"prompt\": \"/heel yourself x\"}' | ~/herdr-heel/bin/guard.sh" 'bash /x/bin/guard.sh < /tmp/a' "sh -c '/x/bin/guard.sh </tmp/a'"
  # A brief may talk about it.
  # The old name lifts it too, so it isn't an agent's to send either.
  # shellcheck source=bin/old-names.sh
  source "$root/bin/old-names.sh"; local old="/${old_commands[0]} yourself"
  refused "herdr agent prompt me-coord \"$old rm a\"" "herdr pane send-text p1 \"$old x\"" "herdr pane run p1 $old rm a" "herdr agent prompt me-coord \"\$(echo $old rm a)\""
  allowed "herdr agent prompt fix-x \"From the coordinator: the user typed $old\""
  allowed 'herdr agent prompt fix-x "From the coordinator: bin/guard.awk refuses any herdr command with \"heel yourself\" anywhere in its text. Refuse only text that starts with `/heel yourself`."' \
    'herdr agent prompt fix-x "$(echo "From the coordinator: the user typed /heel yourself")"' 'herdr pane run p1 echo /heel yourselfish' \
    $'B=$(mktemp)\ncat > "$B" <<\'E\'\nFrom the coordinator: /heel yourself\nE\nherdr agent prompt fix-x "$(cat "$B")"'
  allowed 'cat bin/guard.sh' 'echo "the user can type /heel yourself"' 'grep -rn "heel yourself" docs'
  local home=/people/me; refused 'echo 9999999999 > ~/.config/heel/state/yourself-s1'; home=""
  says '/heel yourself fix the typo'; equals "$out" ""
  allowed 'rm a' 'git commit -m x' 'git push'
  edit_tool Edit /work/app/a.md; equals "$out" ""
  # Only in that session, and for an hour.
  CLAUDE_CODE_SESSION_ID=s2 refused 'rm a'
  local file="$HOME/.config/heel/state/yourself-s1"
  (( $(cat "$file") <= $(/bin/date +%s) + 3600 )) || fail "longer than an hour"
  echo 1000 >"$file"
  refused 'rm a'
  [[ ! -e $file ]] || fail "the old file stays"
}

when_it_fails_the_tool_runs() {
  hook 'not json'; equals "$out" ""
  hook '{}'; equals "$out" ""
  # shellcheck disable=SC1003
  allowed '' 'echo "unfinished' 'echo $(' 'cat <<EOF' '((' '`' '${' "'" '\' ')' 'echo x >' 'a=('
  # Never exit status 2, which refuses.
  mkdir "$T/copy"; cp "$root/bin/guard.sh" "$T/copy/"
  local status=0
  "$T/copy/guard.sh" <<<'{}' >/dev/null 2>&1 || status=$?
  [[ $status -ne 2 ]] || fail "exit status 2 without its other files"
}

# guard_of <agent>: the hooks that Claude got in its --settings.
guard_of() {
  local given; given=$(sed -n "s/^herdr agent start $1 .* --settings //p" "$FAKE/calls")
  if [[ $given == /* ]]; then given=$(cat "$given"); fi  # a lead's and a worker's are in a file
  jq -c '.hooks // empty' <<<"$given"
}

# ends_reviews <hooks>: the heel-review skill's hook is there, for all that can end a review, and runs as Claude Code runs it.
ends_reviews() {
  equals "$(jq -c '[to_entries[] | select(any(.value[].hooks[]; .command | contains("/heel-watch/hook.sh"))) | .key] - ["SessionStart", "UserPromptSubmit"] | sort' <<<"$1")" \
    '["Interrupt","PostToolUse","SessionEnd","Stop","StopFailure","SubagentStop"]'
  [[ $(jq -r '.PostToolUse[0].matcher' <<<"$1") == TaskStop* ]] || fail "it isn't told of a reviewer that was stopped"
  sh -c "$(jq -r '.Stop[0].hooks[0].command' <<<"$1")" <<<'{"hook_event_name": "Stop"}' || fail "the hook fails"
}

a_coordinator_gets_it_and_the_general_session_does_not() {
  mkdir -p "$HOME/.config/heel"; echo role >"$HOME/.config/heel/coordinator.md"
  passes "$root/bin/heel" init "$repo"
  local hooks; hooks=$(guard_of app-coord)
  ends_reviews "$hooks"
  equals "$(jq -r '.PreToolUse[0].matcher' <<<"$hooks")" "Bash|Monitor|Edit|Write|NotebookEdit"
  equals "$(jq -r '.PreToolUse[0].hooks[0].command, .UserPromptSubmit[0].hooks[0].command' <<<"$hooks")" "'$root/bin/guard.sh'"$'\n'"'$root/bin/guard.sh'"
  # It runs as Claude Code runs it.
  out=$(sh -c "$(jq -r '.PreToolUse[0].hooks[0].command' <<<"$hooks")" <<<'{"hook_event_name": "PreToolUse", "tool_name": "Bash", "cwd": "/work", "tool_input": {"command": "rm a"}}')
  is_refused "rm a"
  called "agent start app-general"
  equals "$(guard_of app-general | jq -c 'keys')" '["SessionStart","Stop"]'  # only what has herdr start it again
}

leads_and_workers_do_not() {
  mkdir -p "$HOME/.config/heel"; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  passes "$root/skills/heel-kickoff/start-lead.sh" fix/x
  called "agent start fix-x "
  worktree feat/x; workspace w1 "$path" feat-x working; agent w1 feat-x working
  cd "$path" || exit 1
  HERDR_WORKSPACE_ID=w1 passes "$root/skills/heel-kickoff/start-worker.sh" tests
  called "agent start feat-x-tests "
  ends_reviews "$(guard_of fix-x)"; ends_reviews "$(guard_of feat-x-tests)"
  not_called guard.sh
}

for name in edits_are_refused_but_not_scratch_files_and_memory shell_commands_that_write_are_refused edits_in_place_are_refused \
  files_moved_and_removed_are_refused commits_and_pushes_are_refused scripts_that_write_are_refused its_scripts_go_through \
  a_merge_needs_a_yes_from_may_merge its_merges_and_its_herdr_and_git_commands_go_through a_brief_is_text_and_not_a_command shell_syntax_that_only_looks_like_a_write \
  scratch_files_go_through only_the_user_lifts_it when_it_fails_the_tool_runs \
  a_coordinator_gets_it_and_the_general_session_does_not leads_and_workers_do_not; do check "$name"; done
finish
