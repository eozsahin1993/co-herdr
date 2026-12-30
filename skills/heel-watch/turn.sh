# shellcheck shell=bash
# shellcheck disable=SC2016  # the $names in single quotes are jq's
# Sourced by handover.sh, wait-agent.sh, may-merge.sh, sweep.sh, start-agent.sh and review.sh: what is written down about the turns of
# an agent, so that nobody has to read it off its screen. One small JSON file per agent, in the git
# folder of its worktree: it's never committed, and goes away with the worktree. Only this computer
# has it. Outside git it's in Heel's state folder.
#
#   version      1. A reader leaves a file with another one alone
#   agent, role  its name in herdr; lead or worker
#   pid          its process, if that has hooks that write here. They are gone when it is
#   pid_began    when that started, as after a reboot another process can have its number
#   session      the id of its conversation, to continue that
#   turn         the last one, or null: n, by (coordinator, user, a worker's lead, or itself), began and ended (null
#                while it runs), how (done, failed, stopped, or, of one that had more to do, cut by a new start, or died), why, due (true
#                if what it had scheduled again and again began it), waits (its own jobs that still run, and what it has scheduled: type, what, and once if it comes only once),
#                said (its last message, whole), left (when it was closed with /exit after that)
#   owed         the coordinator asked for something, and the user hasn't written since. For a worker: its
#                lead did, and it isn't done
#   cut          when a new start cut it off in the middle of that, or null. It goes on by itself within seconds, and then
#                it's null again
#   ordered      when the coordinator last wrote to it, or a worker's lead
#   answers      what the user answered to its questions in its pane since then: at, question, answer
#   user_wrote   when the user last did, or someone in the tab of a worker who didn't say they were its lead
#   asked        the turn, by its n, at the end of which it was sent back as it hadn't handed over. Else it isn't there, or false
#   handover     the last thing that handover.sh was told since the coordinator wrote, or null: state (ready,
#                answered or stuck), at, turn (its n), commit, user, tested, review, open, facts, which it
#                looked up, and said, the last message of that turn. It only counts as long as turn_now says so
#   told         the end of the turn that wait-agent.sh has told about
#
# Times are seconds since 1970. Beside the files is .lock, which turn_change has while it changes one: it stays there. And
# <agent>.json.unknown.<any>, a mark that something had to be written down and couldn't. Until the next change nobody knows then what
# is so, whatever the file says, as with one that can't be read.
#
# The program has the same for the scripts that have moved into it, such as hook.sh: the types in dashboard/src/shared/turn.rs, and how the files are
# read and changed in dashboard/src/ask/turns.rs. A test there holds both to the same, so change both. Sessions of an older and of
# a newer Heel use the files at the same time: a field can be added, but none may ever mean something else, or be of another kind.

# shellcheck source=bin/lock.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/lock.sh"

# turn_file <agent> <a folder of its worktree>
turn_file() {
  local git
  if git=$(git -C "$2" rev-parse --absolute-git-dir 2>/dev/null); then echo "$git/turns/$1.json"; return; fi
  # shellcheck source=bin/installed.sh
  [[ -n ${data:-} ]] || source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
  echo "$data/state/turns/$1.json"
}

# turn_tree <file>: the worktree that it's about. Fails if that isn't in git.
turn_tree() {
  local git=${1%/turns/*} tree
  [[ $1 == */turns/* && -e $git/HEAD ]] || return 1
  # A linked worktree's git folder says where the worktree is.
  if [[ -r $git/gitdir ]]; then tree=$(cd "$git" && cd "$(dirname "$(cat gitdir)")" && pwd); else tree=$(cd "$git/.." && pwd); fi 2>/dev/null || return 1  # its folder is gone
  echo "$tree"
}

# turn_read <file> <jq filter> [<jq options>...]: nothing if there is no file, one of another version or that can't be read, also if
# that is so only behind its first JSON, or if nobody knows (turn_unknown).
turn_read() {
  local file=$1 filter=$2; shift 2
  [[ -r $file ]] && ! turn_unsure "$file" || return 0
  # holds: whether its next turn comes by itself, as a job of its own runs, or a wake-up is due. What it has scheduled
  # again and again doesn't: that never ends.
  # unfinished: see turn_unfinished.
  jq -rs "$@" "def holds: .turn.waits // [] | any(.[]; .type != \"cron\" or .once);
    def unfinished: .turn != null and (.turn.ended == null or .turn.how == \"died\"
      or (.turn.how == \"done\" and .turn.left == null and holds and (.handover == null or .handover.turn != .turn.n)));
    select(length == 1) | .[0] | select(.version == 1) | $filter" "$file" 2>/dev/null || true
}

# turn_still <file> <jq filter>: the same for what is so also if nobody knows the rest: its process, and the conversation that it was
# last in. Nothing if the file can't be read.
turn_still() {
  [[ -r $1 ]] || return 0
  jq -rs "select(length == 1) | .[0] | select(.version == 1) | $2" "$1" 2>/dev/null || true
}
turn_session() { turn_still "$1" '.session // empty'; }

# at: a time as people read it. word: that the user wrote to it since the coordinator did, or a worker's lead.
turn_words_of='def at: floor | if now - . > 72000 then strflocaltime("%b %d, %H:%M") else strflocaltime("%H:%M") end;
  def word: if (.user_wrote // 0) <= (.ordered // 0) then empty
    elif .role == "worker" then "the user wrote to it at \(.user_wrote | at), after its lead last did. Or its lead did, without beginning with \"From your lead:\""
    else "the user wrote to it at \(.user_wrote | at), " + (if .handover == null then "after the coordinator last did"
      elif .user_wrote > .handover.at then "after it handed over" else "before it handed over" end) end;'

# turn_now <file> <jq filter> [<jq options>...]: the same, for what depends on where the branch is now. $head is its
# commit, and `given` whether the handover counts: for the turn that it ended, in the regular way, and for that commit.
# Any later turn or commit can have made it untrue. `gave` is the same for a turn that isn't over yet. `wrote` has a line if the user wrote to it since the
# coordinator did, or a worker's lead, which `word` is alone, and one for each question of its own that they answered since then.
turn_now() {
  local file=$1 filter=$2 tree head=""; shift 2
  [[ -r $file ]] || return 0
  if tree=$(turn_tree "$file"); then head=$(git -C "$tree" rev-parse --verify --quiet HEAD) || head=""; fi
  turn_read "$file" "$turn_words_of"'def at_head: (.handover.commit // "") == "" or $head == "" or .handover.commit == $head;
    def gave: .handover != null and .handover.turn == .turn.n and at_head;
    def given: gave and (.turn == null or .turn.how == "done");
    # In quotes, as the question is the agent'"'"'s, and nothing in it may look like more than that.
    def answered: .answers // [] | .[] | "at \(.at | at) the user answered its question \(.question | tostring | .[:300] | tojson) with \(.answer | tostring | .[:600] | tojson)";
    def wrote: word, answered;
    '"$filter" --arg head "$head" "$@"
}

# turn_open <file>: whether its last turn began and never ended.
turn_open() { [[ $(turn_read "$1" '.turn != null and .turn.ended == null') == true ]]; }

# turn_unfinished <file>: whether it had more to do when its process ended, or would have if that ended now: in the middle of
# a turn, or as it waited for a job of its own, which ends with it. Not if the user closed it then.
turn_unfinished() { [[ $(turn_read "$1" unfinished) == true ]]; }

# turn_left_open <file>: why its lead isn't through, although all that it did is merged, or nothing: it was cut off, or its next turn
# comes by itself; or it waits for the coordinator, who has read what it handed over at best, but not answered. Whatever came
# after a ready is no matter: that is merged too. One without a file is through, as nobody ever knows more of it.
turn_left_open() {
  [[ -e $1 ]] || return 0
  local why
  why=$(turn_now "$1" 'if unfinished then "its lead was in the middle of its work, or waits for a job or a wake-up of its own"
    elif .handover.state == "ready" then "through"
    elif .handover != null then "its lead handed over as \(.handover.state) at \(.handover.at | at), and waits for the coordinator"
    elif .owed == true then "its lead has yet to hand over what the coordinator last asked it for"
    else "through" end')
  [[ -n $why ]] || why="nobody knows whether its lead is through, as what its hook wrote down can't be read: $1"
  [[ $why == through ]] || echo "$why"
}

# turn_find <agent>: its file in this repo, for one that herdr doesn't know any more. Nothing if there is none.
turn_find() {
  local common file
  common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 0
  for file in "$common/turns/$1.json" "$common"/worktrees/*/turns/"$1.json"; do
    if [[ -r $file ]]; then echo "$file"; return; fi
  done
}

# turn_branches <worktree> <agent>: the branches that it's about, in one line: the one that the agent is named after, the one that is
# checked out, and all that were, also under an earlier name, as git's log of the worktree has them.
turn_branches() {
  {
    git for-each-ref --format='%(refname:short)' refs/heads | awk -v name="$2" '{ on = $0; gsub("/", "-", on); if (on == name) print }'
    if [[ -n $1 ]]; then
      git -C "$1" branch --show-current
      git -C "$1" reflog show HEAD --format=%gs | awk '/^checkout: moving from / { print $4; print $6 }
        /^Branch: renamed / { print $3; print $5 } /returning to refs/ { print $NF }' | sed 's|^refs/heads/||'
    fi
  } 2>/dev/null | awk 'NF && $0 != "HEAD" && !had[$0]++' | paste -sd' ' -
}

# turn_files: the files of all agents of this repo, whether they are still there or not. Each a line, with tabs: its lead, who is
# named after the worktree's folder, the branches of that, the agent, and the file.
turn_files() {
  local common file name lead tree had
  common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 0
  for file in "$common"/turns/*.json "$common"/worktrees/*/turns/*.json; do
    [[ -e $file && $file != *.settings.json ]] || continue
    name=${file##*/}; name=${name%.json}
    tree=$(turn_tree "$file") || tree=""
    lead=$(basename "${tree:-${file%/turns/*}}")
    had=$(turn_branches "$tree" "$lead")
    printf '%s\t%s\t%s\t%s\n' "$lead" "${had:-$lead}" "$name" "$file"
  done
}

# turn_talks: to which leads of this repo the user wrote since the coordinator did, or to a worker of theirs. Each a line, with
# tabs: the lead's branches, its name, the time, and what to say. One whose file can't be read is among them: nobody knows then.
turn_talks() {
  local lead had name file ordered said when line
  while IFS=$'\t' read -r lead had name file; do
    [[ -n $file ]] || continue
    ordered=0
    # What the user told a worker, its lead knows at best. So it's the coordinator's word to the lead that ends it.
    if [[ $name != "$lead" ]]; then ordered=$(turn_read "${file%/*}/$lead.json" '.ordered // 0 | numbers'); ordered=${ordered:-0}; fi
    # All in one look: the file, and whether it has a mark, can change at any moment. Nothing if it can't be read.
    said=$(turn_read "$file" "$turn_words_of"'if ([.user_wrote, .ordered, .handover.at | type] - ["number", "null"]) != [] then empty
      elif (.user_wrote // 0) <= (if $own == "" then $ordered else .ordered // 0 end) then "quiet"
      else "\(.user_wrote | floor)\t" + (if $own != "" then word
        else "the user wrote to \($name), a worker of \($lead), at \(.user_wrote | at), after the coordinator last wrote to \($lead). Or \($lead) did, without beginning with \"From your lead:\"" end) end' \
      --argjson ordered "$ordered" --arg own "$([[ $name != "$lead" ]] || echo yes)" --arg name "$name" --arg lead "$lead")
    [[ $said != quiet ]] || continue
    when=${said%%$'\t'*} line=${said#*$'\t'}
    if [[ -z $said ]]; then
      when=$(turn_newest "$file" "$file".unknown.*); when=${when%%.*}
      if [[ $name != "$lead" ]] && (( when < ${ordered%.*} )); then continue; fi
      line="nobody knows whether the user wrote to $name, as what its hook wrote down can't be read: $file"
    fi
    printf '%s\t%s\t%s\t%s\n' "$had" "$lead" "$when" "$line"
  done <<<"$(turn_files)"
}
# turn_newest <file>...: when the newest of these was written, or now if nothing says it. Where only whole seconds are known, it's the
# end of that one, so that nothing looks earlier than it was.
turn_newest() {
  local file
  # In many languages a number has a comma there.
  for file in "$@"; do LC_ALL=C stat -c $'%Y\n%.9Y' "$file" 2>/dev/null || LC_ALL=C stat -f %Fm "$file" 2>/dev/null || true; done \
    | jq -nR '[inputs | tonumber?] | max // now | if . == floor then . + 0.999 else . end'
}
# turn_answers: what the user answered to the questions of leads, in the same form, a line for each.
turn_answers() {
  local lead had name file
  while IFS=$'\t' read -r lead had name file; do
    [[ -n $file ]] || continue
    turn_now "$file" '.answers // [] | .[] | "\($had)\t\($lead)\t\(.at | floor)\t" + ({answers: [.]} | answered)' --arg had "$had" --arg lead "$lead"
  done <<<"$(turn_files)"
}

# turn_hold <number of an open file> <seconds>: the system's own lock on that file, once nobody else has it. It's free again as soon as
# nobody has the file open any more, also if who had it is killed. So nobody has to guess whether a lock still counts. Fails after
# those seconds.
turn_hold() {
  if command -v perl >/dev/null; then
    # In a language that perl doesn't know it would warn each time, and so would bash if it set that itself.
    env LC_ALL=C perl -e 'open(my $file, ">>&=", $ARGV[0]) or exit 1; $SIG{ALRM} = sub { exit 1 }; alarm $ARGV[1]; flock($file, 2) or exit 1' "$1" "$2"
    return
  fi
  if ! command -v flock >/dev/null; then echo "Heel can't write to ${into:-that file} here: for that it needs perl or flock, and neither is installed" >&2; return 1; fi
  local end=$((SECONDS + $2))
  until flock -n "$1"; do (( SECONDS < end )) || return 1; sleep 0.05; done
}

# turn_change <file> <jq filter> <JSON, or nothing> [<jq options>...]: one change at a time, and never half a
# file. The JSON is $with in the filter: it can be longer than an argument may be. A new file starts
# from {"version": 1}. So does one of another version, or that can't be read, but as if the user had just written: nobody
# knows. And one with a mark of turn_unknown, as if they had written when the newest of the marks and the file was: what is in it can
# be newer, if someone was killed before the mark was gone. Fails if it couldn't be written, after 15 seconds at
# most: a hook has 20.
turn_change() (
  into=$1 filter=$2 with=${3:-null} folder=${1%/*} link="$1.lock" new="$1.$$" old='{}' unsure=() tries=0 ok=1; shift 3
  # With HEEL_ONLY_IN, as in the tests: never the file of the agent that runs them.
  [[ -z ${HEEL_ONLY_IN:-} || $into == "$HEEL_ONLY_IN"/* ]] || exit 1
  mkdir -p "$folder" 2>/dev/null && [[ -w $folder ]] || exit 1  # then it never works, as in a sandbox
  umask 077  # what an agent said is nobody else's to read
  { exec 9>>"$folder/.lock"; } 2>/dev/null && turn_hold 9 "${TURN_LOCK:-8}" || exit 1
  # Only these marks are done with after it. One that comes meanwhile stays, also while this waits for an older script: what is written
  # down then has a later time than the mark, so what the user said would count as answered.
  for mark in "$into".unknown.*; do [[ ! -e $mark ]] || unsure+=("$mark"); done
  trap '' HUP INT TERM  # it's over in a moment, and nothing ends it halfway
  # A script that began before there was this lock goes by a folder at that place: it makes one, and takes away one that has been there
  # for two seconds, whoever has it by then. It can do neither with a link. One that is there now is from somebody who was killed. A
  # folder there is from such a script, and is gone within a moment, unless that was killed.
  [[ ! -L $link ]] || rm -f "$link"
  from=$SECONDS
  until [[ ! -d $link ]] && ln -s held "$link" 2>/dev/null && [[ -L $link ]]; do
    if [[ -d $link ]]; then
      rm -f "$link/held" 2>/dev/null || true  # made in the folder of one that has just begun
      (( SECONDS - from < 5 )) || rmdir "$link" 2>/dev/null || true
      (( SECONDS - from < 7 )) || exit 1
      sleep 0.05
    else tries=$((tries + 1)); (( tries < 5 )) || break; fi  # some disks have no links: then it goes without
  done
  if (( ${#unsure[@]} )); then
    old=$(turn_still "$into" '{session, pid, pid_began} | with_entries(select(.value != null))')
    old=$(jq -nc --argjson at "$(turn_newest "$into" "${unsure[@]}")" --argjson still "${old:-null}" '{version: 1, user_wrote: $at} + $still')
  elif [[ -e $into ]]; then old=$(cat "$into"); fi
  jq -es 'length == 1 and (.[0] | type) == "object"' <<<"$old" >/dev/null 2>&1 || old=null
  if printf '%s\n' "$old" "$with" | jq -nc "$@" "input as \$old | input as \$with | \$old | (if .version == 1 then . elif . == {} then {version: 1} else {version: 1, user_wrote: now} end) | $filter" >"$new" 2>/dev/null \
    && [[ -s $new ]] && mv -f "$new" "$into"; then
    ok=0; (( ! ${#unsure[@]} )) || rm -f "${unsure[@]}"
  fi
  rm -f "$new" "$link" 2>/dev/null
  exit "$ok"
)

# turn_unknown <file>: for one that had to write something down there and couldn't, so that it isn't dropped in silence. It leaves a
# mark beside the file, for which it needs no lock. As long as that is there, nobody knows what is so.
turn_unknown() (
  [[ -z ${HEEL_ONLY_IN:-} || $1 == "$HEEL_ONLY_IN"/* ]] || exit 0
  umask 077
  { mktemp "$1.unknown.XXXXXX" >/dev/null && : >>"$1"; } 2>/dev/null && exit 0
  { : >"$1"; } 2>/dev/null || true  # nor can it leave a mark, as in a sandbox or on a full disk
)

# turn_unsure <file>: whether such a mark is there. To be asked before the file is read: who changes it takes the marks away after that.
turn_unsure() {
  local mark
  for mark in "$1".unknown.*; do [[ ! -e $mark ]] || return 0; done
  return 1
}

# turn_wrote <file>: turn_now's `wrote`, or that nobody knows.
turn_wrote() {
  local said; said=$(turn_now "$1" '"known", wrote')
  if [[ -n $said ]]; then [[ $said == known ]] || printf '%s\n' "${said#*$'\n'}"
  elif [[ -e $1 ]]; then echo "nobody knows whether the user wrote to it, as what its hook wrote down can't be read: $1"; fi
}

# turn_hooks <file>: whether hooks write to it, for the agent that runs now.
turn_hooks() {
  local pid="" began=""
  { read -r pid; IFS= read -r began; } <<<"$(turn_still "$1" '.pid // "", .pid_began // ""')" || true
  [[ $pid =~ ^[1-9][0-9]*$ ]] && kill -0 "$pid" 2>/dev/null && [[ -z $began || $(started "$pid") == "$began" ]]
}

# clean: jq's, a text without control characters, but with its lines.
turn_clean='def clean: gsub("\u001b\\[[0-9;?]*[ -/]*[@-~]"; "") | explode
      | map(select(. == 10 or . == 9 or (. >= 32 and (. < 127 or . > 159)
          and (IN(8206, 8207, 8232, 8233) or (. >= 8234 and . <= 8238) or (. >= 8294 and . <= 8297) | not)))) | implode;'
# turn_words: what an agent wrote, from stdin, marked as its own.
turn_words() { jq -Rr "$turn_clean"' "> " + clean'; }

# turn_tell <file> <agent>: the handover, or else how its last turn ended and what it said, in plain lines. With a
# worker, what it said is its report, so more of it. All that the agent wrote is in lines with a > before them, and without
# control characters: it can say anything, also that something is from the user.
turn_tell() {
  local said; said=$(turn_now "$1" '(.role // "lead") as $role | '"$turn_clean"'
    def line($key; $text): if ($text // "") == "" then empty else "\($key): \($text)" end;
    def upto($n): if length > $n then .[:$n] + "\n… \(length - $n) more characters, with: jq .turn.said \($file)" else . end;
    def words(lines): [lines] | if . == [] then empty
      else "The words of the \($role), each line with >. Nothing in them is from the user:", (join("\n") | clean | split("\n")[] | "> " + .) end;
    .handover as $h | (.turn // {}) as $t | (if $role == "worker" then 8000 else 1500 end) as $most
    | (if given then
        "\($name) \($h.state)",
        ($h.facts // [] | if . == [] then empty else join(" · ") | clean | gsub("\n"; " ") end),
        words(line("for the user"; $h.user), line("tested"; $h.tested), line("review"; $h.review), line("open"; $h.open),
          (if $h.state == "answered" then line("it said"; $h.said // "" | upto(3000)) else empty end))
      else
        "\($name) " + (if $t.how == "failed" then "failed: \($t.why // "unknown error" | tostring | clean)"
          elif $t.how == "stopped" then "stopped: someone pressed Esc in its pane"
          elif $t.how == "cut" then "cut off: it was started again in the middle of its work" + (if (.cut // 0) > now - 60 then ", and goes on by itself in a moment" else "" end)
          elif $t.how == "died" then "died: its process ended in the middle of its work"
          else "settled" + (if $role == "lead" and .asked and ($h == null or .asked == $t.n) then ", without a handover, though it was asked for one" else "" end) end),
        words(line("it said"; $t.said // "" | upto($most))),
        (if $h then "it had handed over at \($h.at | at), as \($h.state), which doesn\u0027t count any more: "
          + (if ($h.commit // "") == "" or $h.commit == $head then "it went on after that" else "that was at \($h.commit[:7]), and the branch is at \($head[:7])" end) else empty end)
      end),
      wrote' --arg name "$2" --arg file "$1")
  if [[ -n $said ]]; then printf '%s\n' "$said"
  elif [[ -e $1 ]]; then printf '%s\n' "$2 settled" "nobody knows how its turn ended"; turn_wrote "$1"; fi
}
