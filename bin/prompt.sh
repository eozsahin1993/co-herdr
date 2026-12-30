# shellcheck shell=bash
# shellcheck disable=SC2034  # $empty is for the script that sources it
# Sourced by resume.sh and by dashboard/open.sh: whether a pane is free for us. herdr types a command there, with Enter: behind
# something that the user has typed, both would run as one. And a pane that closes takes along all it shows and all that
# runs in it. So the rule is: a command goes only behind a prompt that is surely empty, a pane is closed only if
# surely nothing in it is the user's, and in every doubt it stays as it is.
#
# For what has moved into the program, dashboard/src/ask/prompt.rs does the same: change both.

# info <pane>: what runs there.
info() { herdr pane process-info --pane "$1" 2>/dev/null | jq -ce '.result.process_info | objects'; }
# at_prompt <info>: whether a shell, and nothing else, is in front.
at_prompt() {
  jq -e '.shell_pid as $shell | .foreground_process_group_id == $shell and (.foreground_processes | length == 1)
    and .foreground_processes[0].pid == $shell
    and (.foreground_processes[0].name | IN("sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "nu", "elvish", "xonsh"))' <<<"$1" >/dev/null
}

# screen_of <pane>: its latest lines, down to the last with something in it. A long one that goes over several rows is one line, as
# what is typed can end like a prompt in the last of them. All numbers are alike, as a prompt can have a clock, and so is
# any width of space. Fails if it's scrolled up: then someone is reading there. In the C locale, as a no-break space is something, too,
# and as a Mac's awk takes some symbols for the same in another one, such as those of two prompts.
screen_of() {
  herdr pane get "$1" 2>/dev/null | jq -e '.result.pane.scroll.offset_from_bottom == 0' >/dev/null || return 1
  herdr pane read "$1" --source recent-unwrapped --lines 60 2>/dev/null | LC_ALL=C sed -E 's/[[:space:]]+/ /g; s/ $//; s/[0-9]+/0/g' \
    | LC_ALL=C awk 'NF { for (; blank; blank--) print ""; print; next } { blank++ }'
}

# parents: each process and its parent. Linux has them in /proc, and a small one has no ps. One can end while this reads.
proc=${HEEL_PROC:-/proc}  # the tests have one of their own
parents() {
  if [[ -r $proc/self/status ]]; then { cat "$proc"/[0-9]*/status 2>/dev/null || true; } | awk '$1 == "Pid:" { pid = $2 } $1 == "PPid:" { print pid, $2 }'
  else ps -axo pid=,ppid=; fi
}
# children_of <info>: the pids of what that shell has started and what still runs, also in the background or stopped: that shows
# nowhere else. Fails if there is no such shell.
children_of() {
  local shell all
  shell=$(jq -er .shell_pid <<<"$1") && all=$(parents) || return 1
  awk -v shell="$shell" '$1 == shell { there = 1 } $2 == shell { printf "%s ", $1 } END { exit !there }' <<<"$all"
}

# A pane that we open has a shell of its own, with nothing of the user's in it. It opens without the focus, so nobody can type
# there before it has that: $used says whether it ever had. look_at <pane> asks, so it goes with each wait.
look_at() { herdr pane get "$1" 2>/dev/null | jq -e '.result.pane.focused == false' >/dev/null || used=true; }

# settled <pane>: waits until a shell is in front there and draws nothing anymore, for ten seconds at most. $screen is how it
# looks then. One that has just opened first starts its shell.
settled() {
  local before=""
  screen=""
  for _ in {1..40}; do
    look_at "$1"
    if screen=$(screen_of "$1") && [[ -n $screen && $screen == "$before" ]] && at_prompt "$(info "$1")"; then return 0; fi
    before=$screen
    sleep 0.25
  done
  return 1
}
# is_untouched <pane> <screen>: whether a pane that we opened still looks like that, and nobody has been there. Then a command can
# go in.
is_untouched() {
  local now
  [[ -n $2 ]] && ! $used && at_prompt "$(info "$1")" && now=$(screen_of "$1") && [[ $now == "$2" ]]
}

# note_children <pane>: what its shell has started by itself, as some prompts do, in $first: "unknown" if that can't be told, or is
# another one at each look. has_no_job <pane>: whether nothing has come since. Only closing a pane asks for that.
note_children() {
  local before=none
  for _ in 1 2 3 4 5; do
    look_at "$1"
    first=$(children_of "$(info "$1")") || break
    [[ $first != "$before" ]] || return 0
    before=$first
    sleep 0.25
  done
  first=unknown
}
has_no_job() {
  local all child
  [[ $first != unknown ]] && all=$(children_of "$(info "$1")") || return 1
  for child in $all; do [[ " $first" == *" $child "* ]] || return 1; done
}

# learn_prompt <pane> <folder>: how an empty prompt looks there, in $empty: the line where one types, and what is below it, such
# as a status line. A prompt can look like anything, so this types a letter in a pane of its own, as wide as that one, to see
# which line it's on, and closes it again. If that can't be told, $empty is empty, and no prompt counts as one. In $above is what is
# over that line in a new pane, such as what a Mac's own bash says when it starts.
# Fails with 1 without room for such a pane, and with 2 if that one never came to rest: another one wouldn't either. In $probe is
# that pane if it's still open, as someone may have used it meanwhile.
learn_prompt() {
  local before row i was=() is=() used=false first=unknown rests=false
  empty="" above=""
  probe=$(herdr pane split "$1" --direction down --ratio 0.5 --cwd "$2" --no-focus 2>/dev/null | jq -er .result.pane.pane_id) || return 1
  if settled "$probe"; then rests=true before=$screen; note_children "$probe"; fi
  if $rests && herdr pane send-text "$probe" x >/dev/null 2>&1; then
    # A shell can suggest the rest of the line a moment later.
    for _ in {1..6}; do
      settled "$probe" || break
      [[ $screen == "$before" ]] || break
      sleep 0.25
    done
    while IFS= read -r row; do was+=("$row"); done <<<"$before"
    while IFS= read -r row; do is+=("$row"); done <<<"$screen"
    # With a prompt below what was there, something has run.
    if [[ ${#is[@]} -gt ${#was[@]} && ${is[${#is[@]} - 1]} == "${was[${#was[@]} - 1]}" ]]; then used=true; fi
    if [[ ${#was[@]} -eq ${#is[@]} ]]; then
      for i in "${!was[@]}"; do
        if [[ ${was[i]} == "${is[i]}" ]]; then empty+=${empty:+$'\n'${was[i]}}
        elif [[ -z $empty ]] && is_with_text "${was[i]}" "${is[i]}"; then
          empty=${was[i]}
          if (( i > 0 )); then above=$(printf '%s\n' "${was[@]:0:i}"; echo .); fi
        else empty=""; break; fi
      done
    fi
    # A line that goes on can look like this too.
    [[ ${empty%%$'\n'*} != ">" ]] || empty=""
  fi
  look_at "$probe"
  if $used; then empty=""; fi  # what stands there can be the user's
  [[ -n $empty ]] || above=""
  if is_untouched "$probe" "$screen" && has_no_job "$probe" && herdr pane close "$probe" >/dev/null 2>&1; then probe=""; fi
  $rests || return 2
}
# is_with_text <prompt> <line>: whether that line is that prompt with an x typed in it, at its end or before what it has on the right.
is_with_text() {
  local i right typed
  for ((i = ${#1}; i > 0; i--)); do
    right=${1:i} typed=${2#"${1:0:i}"}
    [[ $typed != "$2" ]] || continue
    # The Mac's own bash matches no pattern that ends in "" as a part of its own.
    if [[ -n $right ]]; then [[ $typed == *"$right" ]] || continue; typed=${typed%"$right"}; fi
    [[ $typed != *x* ]] || return 0
  done
  return 1
}
# is_empty <pane>: whether a shell is in front there, with nothing typed. Needs $empty.
is_empty() {
  local now
  [[ -n ${empty:-} ]] && now=$(info "$1") && at_prompt "$now" && now=$(screen_of "$1") || return 1
  [[ $(tail -n "$(grep -c '' <<<"$empty")" <<<"$now") == "$empty" ]]
}

# only_herdrs <pane> <command> <answer>: whether all there is in it comes from herdr, which typed that command there, and got
# that answer: nothing else in view, or out of it, but the same prompt before and after, and over the first one what a new pane
# has there too, in $above. Nor may its shell have a child: a job in the background, or one that was stopped, shows nowhere else.
only_herdrs() {
  local now children
  now=$(info "$1") && at_prompt "$now" && children=$(children_of "$now") && [[ -z $children ]] || return 1
  herdr pane get "$1" 2>/dev/null | jq -e '.result.pane.scroll | .offset_from_bottom == 0 and .max_offset_from_bottom == 0' >/dev/null || return 1
  herdr pane read "$1" --source recent-unwrapped --lines 60 2>/dev/null | above="${above:-}" LC_ALL=C awk -v command="$2" -v answer="$3" '
    # as screen_of has it
    function alike(line) { gsub(/[[:space:]]+/, " ", line); sub(/ $/, "", line); gsub(/[0-9]+/, "0", line); return line }
    { sub(/[[:space:]]+$/, ""); row[++n] = $0 }
    END {
      while (n && row[n] == "") n--
      first = row[1] == command ? 2 : 1  # typed before the prompt was there
      for (at = first; at <= n; at++) if (length(row[at]) >= length(command) && substr(row[at], length(row[at]) - length(command) + 1) == command) break
      # The prompt has as many rows as there are after the answer. What is over the first one is from the start of the shell.
      rows = n - at - 1; top = at - rows + 1
      if (at > n || row[at + 1] != answer || rows < 1 || top < first) exit 1
      if (top > first) {
        if (split(ENVIRON["above"], over, "\n") - 1 != top - first + rows - 1) exit 1
        for (i = first; i < top; i++) if (alike(row[i]) != over[i - first + 1]) exit 1
      }
      row[at] = substr(row[at], 1, length(row[at]) - length(command)); sub(/[[:space:]]+$/, "", row[at])
      if (row[at] == "") exit 1
      for (i = top; i <= at; i++) if (row[i] != row[at + 2 + i - top]) exit 1
    }'
}
