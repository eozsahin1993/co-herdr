#!/usr/bin/env bash
# Show and change the coordinator's settings: one line per setting, "- Key: value".
#
#   settings.sh show                 all of it: each setting in force, the user's rules and "Next up"
#   settings.sh show --chat          only the settings and the rules, in plain words, for the user to read in the chat
#   settings.sh show --terminal      the same as an aligned table: what `coh settings` prints
#   settings.sh line [--rules]       what decides about reviews and merges, in one line, with the rules below it: other scripts print that
#   settings.sh get <Key>            a setting's value in force
#   settings.sh set <Key> <value>    set it for this project alone
#   settings.sh remove <Key>         take this project's own one out: the shared one counts again
#   settings.sh add '<line>'         add a rule of the user's own, for this project. Not an idea or a question, unless: add --rule '<line>'
#   settings.sh remove '<line>'      take a rule out again
#   settings.sh --shared set|remove|add ...    the same, for all projects
#   settings.sh next                 this project's "Next up" list: ideas and open questions, numbered
#   settings.sh next add '<item>'    put one on it
#   settings.sh next remove <n>      take number n off it
#   settings.sh files                where the settings are: the shared file, then this project's
#   settings.sh tidy [--dry-run]     move an older file's rules and "Next up" to where they are now
#   settings.sh check <Key> <value>  whether it can be set to that: what is wrong with it, or what to know about it
#   settings.sh carry [--dry-run]    in all files: write down for leads what an older Worker model says for them too
#
# For the table that `coh settings` shows (dashboard/src/table.rs), also with --shared for the second:
#   settings.sh table                all that it shows, in lines with tabs: see `table` below
#   settings.sh pick <Key> <value>   as set, but what counts without a line of its own gets none. Prints only what to know about it
#   settings.sh back <Key> …         undoes that: see `back` below
#   settings.sh now <Role> [<model>] what that role's agent runs as now, with that model or with none of its own: model, tab, effort
#
# The project is the repo you run it in (by its main checkout's folder name),
# or the folder itself outside a repo. --project <name> picks one instead.
# --here: this folder is a project, even outside a repo and without any settings yet.
#
# The files, in ~/.config/heel (bin/installed.sh):
#   settings.md                      for all projects: settings, and the user's rules
#   projects/<project>.md            the settings of one project, where it differs
#   projects/notes/<project>.md      its rules and its "Next up" list
#   backup/                          files as they were before `tidy` or `carry` changed them
#
# This is the only place that decides which value is in force: the project's own, else the shared
# one, else the default. Only Merge is never taken from the shared file: a new project, perhaps
# with real users, would then be merged into without anyone having said so.
#
# Until January 2027 all of a project's was in projects/<project>.md. A coordinator from
# before may still write there. So `tidy` runs again before each command that needs the rules or the list.
#
# Each role has a model and an effort, apart, in the words of the agent they are for, or `default` for its own:
# "- Lead model: opus" and "- Lead effort: xhigh". Set together, as in `set 'Lead model' 'opus xhigh'`, they become two
# lines, and one line with both, written by hand, is read as two. A line that names no agent is always for Claude Code.
# One for another agent ends with its name, as in "- Worker model: big (other)", and only counts where the role runs on that.
#
# Until January 2027, `Worker model` was for leads too. The file itself says which it is, as several machines can share it, some
# with an older co-herdr: a `Worker model` in a file without any line for `Lead model` is from before, and is for leads too. So
# this script never leaves one alone: an empty "- Lead model:" beside it says that leads have none of their own there.
#
# The user knows two things by another name than the files have, and both work here: `Workers` is "Busy at once", as it counts
# leads too, and `Merge: me` is "the coordinator", as in a table that the user changes "me" would be the user.
# shellcheck disable=SC2016  # the $0 and $1 in single quotes are awk's
set -euo pipefail

usage() { sed -n '4,20p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "settings.sh: $*" >&2; exit 1; }

# --- The settings there are ---

keys=(Review Merge PRs Permissions Workers "Coordinator model" "Coordinator effort"
  "Lead model" "Lead effort" "Worker model" "Worker effort" "Compact at" Animations "Message color" Agent)

a_word='[A-Za-z0-9][^[:space:]]*'
# about <Key>: what it is without a line of its own, in $default, and what it may be, in $allowed
# and, in words, $values. Fails if there is no such setting.
about() {
  default="" values=""
  case $1 in
    Review) default=skim allowed='none|skim|thorough' ;;
    Merge) default=you allowed='you|me' values="you or the coordinator" ;;
    PRs) default=single allowed='single|stacked' ;;
    Workers) default=none allowed='none|[1-9][0-9]*' values="no limit or a number, 1 or more" ;;
    Permissions) default=auto allowed='auto|manual|acceptEdits' ;;
    "Coordinator model") allowed="$a_word" values="a model and, after it, an effort: such as opus xhigh" ;;
    "Lead model"|"Worker model") allowed="$a_word" values="auto, or a model and, after it, an effort: such as opus xhigh" ;;
    "Coordinator effort"|"Lead effort"|"Worker effort") allowed="$a_word" values="an effort of its agent, such as high" ;;
    "Compact at") allowed='default|[1-9][0-9]{0,8}[kK]?' values="a number of tokens, such as 200k" ;;
    Animations) default=on allowed='on|off' ;;
    # As agent_message_colors in agents/claude.sh.
    "Message color") default=off allowed='off|theme|blue|teal|purple|amber|blue-light|teal-light|purple-light|amber-light' ;;
    Agent) allowed='[^[:space:]]+' values="a kind of agent, such as claude" ;;
    *) return 1 ;;
  esac
  [[ -n $values ]] || values=${allowed//|/, }
}
is_setting() { local default values allowed; about "$1"; }
# is_allowed <Key> <value>
is_allowed() {
  local default values allowed
  about "$1" && [[ $2 =~ ^($allowed)$ ]] || return 1
  [[ "$1:$2" != "Coordinator model:auto" ]]  # nobody is there to pick its own
}
# reads_as <Key> <value>: the same for a value as it's written: a model can have its effort after it, and both an agent's name.
reads_as() {
  local role part said kind model="" effort=""
  if ! of_role "$1"; then is_allowed "$1" "$2"; return; fi
  split_mark "$2"
  if [[ $part == effort ]]; then is_allowed "$1" "$said"; return; fi
  split_words "$said" && is_allowed "$1" "$model" && { [[ -z $effort ]] || is_allowed "$role effort" "$effort"; }
}
# The user's names: label_of <Key> and said_as <Key> <value> give them, in $label and $said_so. key_of <name> and
# value_of <Key> <value> take them, and those of the files.
label_of() { label=$1; [[ $1 != Workers ]] || label="Busy at once"; }
said_as() {
  said_so=$2
  case $1:$2 in Merge:me) said_so="the coordinator" ;; Workers:none) said_so="no limit" ;; esac
}
key_of() { case $1 in "Busy at once"|"busy at once") echo Workers ;; *) printf '%s\n' "$1" ;; esac; }
value_of() {
  case $1:$2 in
    "Merge:the coordinator"|Merge:coordinator) echo me ;;
    "Workers:no limit") echo none ;;
    *) printf '%s\n' "$2" ;;
  esac
}
roles=(Coordinator Lead Worker)
# of_role <Key>: whether it's the model or the effort of a role: that is then in $role, and which of the two in $part.
of_role() { role=${1% *} part=${1##* }; [[ $part =~ ^(model|effort)$ && " ${roles[*]} " == *" $role "* ]]; }

# --- Where they are ---

project="" is_shared=false in_project=true here=false
while [[ ${1:-} == --* ]]; do
  case $1 in
    --project) project=${2:?}; shift 2 ;;
    --shared) is_shared=true; shift ;;
    --here) here=true; shift ;;
    *) usage ;;
  esac
done
if [[ -z $project ]]; then
  if common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then
    project=$(basename "$(dirname "$common")")
  else
    project=$(basename "$PWD") in_project=$here  # unless it has settings: a project without a repository
  fi
fi
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
data_was_there=$([[ ! -d $data ]] || echo 1)
shared="$data/settings.md"
own="$data/projects/$project.md"
notes="$data/projects/notes/$project.md"
backups="$data/backup/projects"
# shellcheck source=agents/load.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../agents/load.sh"

shared_words='What the coordinator follows in all your projects. A project'"'"'s own settings, in projects/, win over these. Who merges is only set there.'
own_words="The settings of this project alone: they win over those for all projects, in settings.md. Its rules and \"Next up\" are in projects/notes/$project.md."
notes_words='What the coordinator follows in this project, and what is next up. Tell it to change something, or edit this file.'
old_words='What the coordinator follows in this project. Tell it to change something, or edit this file.'

# --- Reading ---

# For awk. The list "## Next up" isn't settings or rules: an idea there may look like one. What
# is in it has next_up set. key(line) is the setting that a line sets, or "".
KEYS="|$(IFS='|'; echo "${keys[*]}")|"
export KEYS
awk_lib='
  function key(line,   at, name) {
    if (index(line, "- ") != 1 || !(at = index(line, ":"))) return ""
    name = substr(line, 3, at - 3)
    return index(ENVIRON["KEYS"], "|" name "|") ? name : ""
  }
  function value(line) { line = substr(line, index(line, ":") + 1); sub(/^ +/, "", line); return line }
  function blank(line) { return line ~ /^[ \t]*$/ }
  function indented(line) { return line ~ /^[ \t]+[^ \t]/ }  # indented: it belongs to the line above
  # last_below(line, i, n): the last of the n lines that belongs to line i: what is indented below it, also
  # after a blank line. i itself if there is none.
  function last_below(line, i, n,   j, k) {
    j = i
    for (k = i + 1; k <= n; k++) { if (indented(line[k])) j = k; else if (!blank(line[k])) break }
    return j
  }
  /^#+ / { next_up = ($0 ~ /^## Next up *$/) }
'

# value_in <file> <Key>: what the first line with it says there, or nothing.
value_in() {
  [[ -e $1 ]] || return 0
  KEY=$2 awk "$awk_lib"'
    !next_up && index($0, "- " ENVIRON["KEY"] ":") == 1 { print substr($0, length(ENVIRON["KEY"]) + 4); exit }' "$1" | sed 's/^ *//'
}

# split_mark <value>: without the agent that it names, in $said, and that agent in $kind. Other words in brackets are no
# agent's name: they stay in $said, which is then a wrong value, and not one that quietly doesn't count.
split_mark() {
  local like='^(.*) \(([^()]*)\)$' before
  said=$1 kind=claude
  if [[ $1 =~ $like ]]; then
    before=${BASH_REMATCH[1]} like=${BASH_REMATCH[2]}
    if has_agent "$like"; then said=$before kind=$like; fi
  fi
}
# split_words <value>: a model and an effort written together, in $model and $effort. Fails if it's anything else.
split_words() {
  local like="^($a_word)( ($a_word))?\$"
  model="" effort=""
  [[ $1 =~ $like ]] || return 1
  model=${BASH_REMATCH[1]} effort=${BASH_REMATCH[3]:-}
}
# runs_on <Role>: what it runs on: here, or with --shared where a project doesn't say. Leads and workers share one setting so far.
runs_on() {
  local kind=""
  if [[ $1 == Coordinator ]]; then echo "$coordinator_agent"; return; fi
  if ! $is_shared; then kind=$(value_in "$own" Agent) || return 1; fi
  if [[ -z $kind ]]; then kind=$(value_in "$shared" Agent) || return 1; fi
  echo "${kind:-$default_agent}"
}
# is_older <file>: whether its Worker model is for leads too: see the top.
is_older() {
  local lines
  [[ -e $1 ]] || return 1
  lines=$(count_of "Lead model" <"$1") || die "couldn't read $1"
  [[ $lines == 0 ]]
}
# model_line <file> <Role>
model_line() {
  if [[ $2 == Lead ]] && is_older "$1"; then value_in "$1" "Worker model"; else value_in "$1" "$2 model"; fi
}

# read_part <file> <Key>: what the file says for the model or the effort of a role, in $said, and the agent it's for, in $kind.
read_part() {
  local line model effort
  if [[ $2 == *" model" ]]; then
    line=$(model_line "$1" "${2% *}") || return 1
    split_mark "$line"
    if split_words "$said"; then said=$model; fi
    return
  fi
  line=$(value_in "$1" "$2") || return 1
  split_mark "$line"
  [[ -z $said ]] || return 0
  line=$(model_line "$1" "${2% *}") || return 1
  split_mark "$line"
  if split_words "$said"; then said=$effort; else said=""; fi
}
# counts_in <file> <Key>: the value that counts from there. As value_in, but the model or the effort of a role only if it's
# for the agent that runs on, without its name. It fails if the file can't be read: then nothing may start as if it said nothing.
counts_in() {
  local role part said kind on
  if ! of_role "$2"; then value_in "$1" "$2"; return; fi
  read_part "$1" "$2" || return 1
  on=$(runs_on "$role") || return 1
  if [[ -n $said && $kind == "$on" ]]; then printf '%s\n' "$said"; fi
}
# passed_over <Key>: what is said for a role here but doesn't count, as it's for another agent than the one it runs on.
passed_over() {
  local role part said kind on file
  of_role "$1" || return 0
  on=$(runs_on "$role") || return 1
  for file in "$own" "$shared"; do
    read_part "$file" "$1" || return 1
    [[ -n $said ]] || continue
    [[ $kind != "$on" ]] || return 0
    echo "$said is for $kind"
  done
}

# in_force <Key>: its value, in $value, and whose it is, in $from: project, shared, or default.
in_force() {
  local default values allowed
  value=$(counts_in "$own" "$1") from=project
  [[ -z $value ]] || return 0
  if [[ $1 != Merge ]]; then
    value=$(counts_in "$shared" "$1") from=shared
    [[ -z $value ]] || return 0
  fi
  about "$1"
  value=$default from=default
}

# rules_in <file>: the user's own lines there: not the title, the words below it or the list. In the
# shared file not the settings either, nor what is indented below one: more_in has that. In a
# project's notes nothing is a setting, whatever it looks like.
rules_in() {
  [[ -e $1 ]] || return 0
  SETTINGS=$([[ $1 != "$shared" ]] || echo 1) SHARED_WORDS=$shared_words NOTES_WORDS=$notes_words awk "$awk_lib"'
    { line[NR] = $0; in_list[NR] = next_up }
    END {
      for (i = 1; i <= NR; i++) {
        if (ENVIRON["SETTINGS"] != "" && !in_list[i] && key(line[i]) != "") { i = last_below(line, i, NR); continue }
        if (in_list[i] || line[i] == ENVIRON["SHARED_WORDS"] || line[i] == ENVIRON["NOTES_WORDS"] || (i == 1 && line[i] ~ /^# /)) continue
        if (blank(line[i])) { gap = some; continue }
        if (gap) print ""
        gap = 0; some = 1; print line[i]
      }
    }' "$1"
}

# more_in <file>: what it says about a setting besides its value: the lines indented below it, such as
# an exception, and any second line for it.
more_in() {
  [[ -e $1 ]] || return 0
  awk "$awk_lib"'
    { line[NR] = $0; in_list[NR] = next_up }
    END {
      for (i = 1; i <= NR; i++) {
        if (in_list[i] || (k = key(line[i])) == "") continue
        j = last_below(line, i, NR)
        if (seen[k]++ || j > i) for (; i <= j; i++) print line[i]
        i = j
      }
    }' "$1"
}

# lines_of <file>: for each setting that it has, with tabs between: its name, `more` if the file says more about it than a value,
# as has_more, and how the next item in the list starts, to find its place again.
lines_of() {
  [[ -e $1 ]] || return 0
  awk "$awk_lib"'
    { line[NR] = $0; in_list[NR] = next_up }
    END {
      for (i = 1; i <= NR; i++) {
        if (in_list[i] || (k = key(line[i])) == "") continue
        if (k in below) { more[k] = "more"; continue }
        names[++n] = k; below[k] = ""
        j = last_below(line, i, NR)
        if (j > i) more[k] = "more"
        for (j++; j <= NR && line[j] !~ /^#+ /; j++) {
          if (line[j] !~ /^- /) continue
          below[k] = key(line[j]) == "" ? line[j] : "- " key(line[j]) ":"
          sub(/\t.*/, "", below[k])
          break
        }
      }
      for (i = 1; i <= n; i++) printf "%s\t%s\t%s\n", names[i], more[names[i]], below[names[i]]
    }' "$1"
}

next_items() {
  [[ -e $notes ]] || return 0
  awk "$awk_lib"' next_up && /^- / { print ++n ". " substr($0, 3) }' "$notes"
}

# --- Writing ---

work=$(mktemp -d)
lock="" half=""
clean_up() {
  rm -rf "$work"
  [[ -z $half ]] || rm -f "$half" "$half.old"
  [[ -z $lock ]] || rm -f "$lock"
}
trap clean_up EXIT

# take_lock: two sessions may write at once. A lock names the process that has it, so one left by a
# process that was killed doesn't count.
take_lock() {
  local path="$data/state/settings.lock" tries=0 owner
  [[ -z $lock ]] || return 0
  # Gone for a moment, bin/move.sh is moving it and leaves a link: made here, it would be a second one.
  until [[ -z $data_was_there || -d $data ]] && mkdir -p "$data/state" 2>/dev/null && ln -s "$$" "$path" 2>/dev/null; do
    if [[ -d $data/state ]]; then [[ -w $data/state ]] || die "can't write in $data/state, so nothing was changed"
    elif [[ -z $data_was_there || ( -d $data && ! -w $data ) ]]; then die "can't write in $data, so nothing was changed"; fi
    owner=$(readlink "$path" || true)
    if [[ -n $owner ]] && ! kill -0 "$owner" 2>/dev/null; then rm -f "$path"; fi
    (( ++tries < 100 )) || [[ -d $data/state ]] || die "$data/state isn't there and can't be made, so nothing was changed"
    (( tries < 100 )) || die "another session has been changing the settings for 10 seconds, so nothing was changed. If none is: rm $path"
    sleep 0.1
  done
  lock=$path
}

# target_of <file>: the file itself, or what it leads to if it's a link.
target_of() {
  local to=$1 link links=0
  while [[ -L $to ]]; do
    (( ++links < 40 )) || die "$1 is a link that leads nowhere"
    link=$(readlink "$to")
    case $link in /*) to=$link ;; *) to="$(dirname "$to")/$link" ;; esac
  done
  echo "$to"
}

# put <new> <file> [<before>]: gives the file that content, all at once, so that nobody reads half of
# one. If it's a link, what it leads to changes and the link stays. With <before>, it fails
# if the file no longer is what that says: someone else, who knows no lock, has just written there.
put() {
  local to
  to=$(target_of "$2") || exit 1
  mkdir -p "$(dirname "$to")" 2>/dev/null || die "can't write in $(dirname "$to"), so nothing was changed"
  half="$to.new-$$"
  # The copy is for its permissions. Checked, as a full disk must not leave half a file.
  if [[ -e $to ]] && ! cp -p "$to" "$half"; then die "couldn't write beside $to, so it stays as it is"; fi
  if ! { cat "$1" >"$half" && cmp -s "$1" "$half"; }; then die "couldn't write beside $to, so it stays as it is"; fi
  # The old one keeps a second name for a moment, so that what someone writes in it right between
  # the look and the move is seen too, and then the old one comes back.
  if [[ -n ${3:-} ]]; then
    if ! ln "$to" "$half.old" 2>/dev/null; then cp -p "$to" "$half.old" || die "couldn't write beside $to, so it stays as it is"; fi
    if ! cmp -s "$3" "$to"; then rm -f "$half" "$half.old"; half=""; return 1; fi
  fi
  mv -f "$half" "$to" || die "couldn't write $to, so it stays as it is"
  if [[ -n ${3:-} ]]; then
    if ! cmp -s "$3" "$half.old"; then mv -f "$half.old" "$to"; half=""; return 1; fi
    rm -f "$half.old"
  fi
  half=""
}

# rewrite <file> <awk program>: the file, changed by it.
rewrite() {
  local tries=0
  while :; do
    cat "$1" >"$work/before" || die "couldn't read $1, so it stays as it is"
    awk "$awk_lib$2" "$work/before" >"$work/after" || die "couldn't change $1, so it stays as it is"
    if put "$work/after" "$1" "$work/before"; then return; fi
    (( ++tries < 20 )) || die "$1 keeps changing, so it wasn't written"
  done
}

# start_file <file> [<like>]: with its title and words, or those of the file it will become, if it isn't there or is empty.
start_file() {
  [[ ! -s $1 ]] || return 0
  case ${2:-$1} in
    "$shared") printf '# All projects\n\n%s\n\n' "$shared_words" ;;
    "$own") printf '# %s\n\n%s\n\n' "$project" "$own_words" ;;
    "$notes") printf '# %s\n\n%s\n\n' "$project" "$notes_words" ;;
  esac >"$work/start"
  put "$work/start" "$1"
}

# insert <file> <block> [list] [once]: puts the lines of that block after the last line of the settings
# and rules, or of the list "Next up". With `once`, not if that is just what is last there already.
insert() {
  start_file "$1"
  BLOCK=$2 LIST=$([[ " ${*:3} " != *" list "* ]] || echo 1) ONCE=$([[ " ${*:3} " != *" once "* ]] || echo 1) rewrite "$1" '
    BEGIN { while ((getline text < ENVIRON["BLOCK"]) > 0) block[++m] = text }
    function there(i,   j) {
      for (j = 1; j <= m; j++) if (i + j - 1 > NR || line[i + j - 1] != block[j] || listed[i + j - 1] != (ENVIRON["LIST"] != "")) return 0
      return 1
    }
    { line[NR] = $0; listed[NR] = next_up }
    /^#+ / { if (start && !end) end = NR; if (next_up && !start) start = NR }
    END {
      n = NR
      if (m && ENVIRON["LIST"] != "" && !start) { if (n && !blank(line[n])) line[++n] = ""; line[++n] = "## Next up"; start = n }
      at = ENVIRON["LIST"] != "" ? (end ? end - 1 : n) : (start ? start - 1 : n)
      if (start) while (at > 0 && blank(line[at])) at--
      for (i = at; i > 0 && blank(line[i]); i--) {}
      if (ENVIRON["ONCE"] != "" && i >= m && there(i - m + 1)) m = 0
      for (i = 1; i <= at; i++) print line[i]
      if (m && at && !blank(line[at]) && (line[at] !~ /^- / || block[1] !~ /^- /)) print ""
      for (i = 1; i <= m; i++) print block[i]
      if (m && at < n && !blank(line[at + 1])) print ""
      for (i = at + 1; i <= n; i++) print line[i]
    }'
}

# count_of <Key>: how many of the lines on stdin are for that setting. A number, not a yes or no by its
# status, which can't be told from an error.
count_of() { KEY=$1 awk "$awk_lib"'!next_up && index($0, "- " ENVIRON["KEY"] ":") == 1 { n++ } END { print n + 0 }'; }

# set_line <file> <Key> <value>: in place of the first line for it. What is indented below that stays, and so
# does a second line for it with something below: that would belong to another one otherwise. A new one goes above the item
# that starts with $below, if there is such a one, or else to the end.
below=""
set_line() {
  local lines=0
  if [[ -e $1 ]]; then lines=$(count_of "$2" <"$1") || die "couldn't read $1, so it stays as it is"; fi
  if (( lines > 0 )); then
    KEY=$2 LINE="- $2: $3" rewrite "$1" '
      { line[NR] = $0; is_it[NR] = (!next_up && index($0, "- " ENVIRON["KEY"] ":") == 1) }
      !next_up && key($0) == "Lead model" { lead = 1 }
      END {
        if (ENVIRON["KEY"] == "Worker model" && !lead) alone = "- Lead model:\n"  # in place of an empty one: see the top
        for (i = 1; i <= NR; i++) {
          if (!is_it[i]) print line[i]
          else if (!done++) print alone ENVIRON["LINE"]
          else if (last_below(line, i, NR) > i) print line[i]
        }
      }'
  else
    printf '%s\n' "- $2: $3" >"$work/line"
    if [[ $2 == "Worker model" ]] && { [[ ! -e $1 ]] || is_older "$1"; }; then printf '%s\n' "- Lead model:" "- $2: $3" >"$work/line"; fi
    if [[ -n $below && -e $1 ]] && BELOW=$below awk "$awk_lib"'!next_up && index($0, ENVIRON["BELOW"]) == 1 { there = 1 } END { exit !there }' "$1"; then
      BELOW=$below BLOCK="$work/line" rewrite "$1" '
        !next_up && !done && index($0, ENVIRON["BELOW"]) == 1 { while ((getline text < ENVIRON["BLOCK"]) > 0) print text; done = 1 }
        { print }'
    else insert "$1" "$work/line"; fi
  fi
}

# part_lines <file> <Role>: makes two lines of one that has the model and the effort of a role.
part_lines() {
  local said kind model effort mark
  split_mark "$(value_in "$1" "$2 model")"
  if ! split_words "$said" || [[ -z $effort ]]; then return 0; fi
  mark=$([[ $kind == claude ]] || echo " ($kind)")
  [[ -n $(value_in "$1" "$2 effort") ]] || set_line "$1" "$2 effort" "$effort$mark"
  set_line "$1" "$2 model" "$model$mark"
}

# drop_line <file> <Key, or a whole rule>: takes out its lines, with what is indented below them. $work/dropped has them all. Of Lead model an
# empty one stays beside a Worker model, which would be for leads too otherwise.
drop_line() {
  : >"$work/dropped"
  [[ -e $1 ]] || return 0
  KEY=$2 DROPPED="$work/dropped" rewrite "$1" '
    { line[NR] = $0; is_it[NR] = (!next_up && index($0, "- " ENVIRON["KEY"] ":") == 1) }
    !next_up && $0 == "- " ENVIRON["KEY"] { whole[NR] = 1; as_whole = 1 }  # then only that, not one that begins with it
    !next_up && key($0) == "Worker model" { leave = (ENVIRON["KEY"] == "Lead model") }
    END {
      printf "" > ENVIRON["DROPPED"]
      for (i = 1; i <= NR; i++) {
        if (!(as_whole ? whole[i] : is_it[i])) { print line[i]; continue }
        if (leave && !left++) print "- Lead model:"
        for (j = last_below(line, i, NR); i <= j; i++) print line[i] > ENVIRON["DROPPED"]
        i = j
      }
    }'
}

# split_own: sorts $work/old, a copy of this project's file, into $work/own (its settings),
# $work/rules and $work/list. Every line ends up in one of them, except:
#   - the words below the title, which are written anew;
#   - a setting that the shared file says the same of. Never Merge, nor one that is there twice,
#     where the first counts, or that has lines of its own below it. Nor an older Worker model, and of Lead model an
#     empty line stays, as drop_line says.
# What is indented below a setting belongs to it.
split_own() {
  : >"$work/own"; : >"$work/rules"; : >"$work/list"
  SHARED=$([[ ! -r $shared ]] || echo "$shared") OUT=$work TITLE="# $project" \
    WORDS=$own_words OLD_WORDS=$old_words awk "$awk_lib"'
    # Blank lines wait until a line follows, so that none are left at the end or the start.
    function out(file, text) {
      if (blank(text)) { if (file in some) gap[file] = gap[file] text "\n"; return }
      printf "%s%s\n", gap[file], text > file
      gap[file] = ""; some[file] = 1
    }
    { line[NR] = $0; in_list[NR] = next_up }
    END {
      own = ENVIRON["OUT"] "/own"; rules = ENVIRON["OUT"] "/rules"; list = ENVIRON["OUT"] "/list"
      if (ENVIRON["SHARED"] != "") {
        while ((getline text < ENVIRON["SHARED"]) > 0) {
          if (text ~ /^#+ /) skip = (text ~ /^## Next up *$/)
          k = key(text)
          if (!skip && k != "" && !(k in says)) says[k] = value(text)
        }
      }
      # A model with its effort on one line, by hand, is read as two: then all lines for models and efforts stay.
      for (i = 1; i <= NR; i++) if (!in_list[i] && (k = key(line[i])) != "") { times[k]++; if (k ~ / model$/ && value(line[i]) ~ / [^(]/) both = 1 }
      first = 1
      if (line[1] ~ /^# /) { print line[1] > own; first = 2 } else print ENVIRON["TITLE"] > own
      printf "\n%s\n\n", ENVIRON["WORDS"] > own
      for (i = first; i <= NR; i++) {
        if (in_list[i]) { if (line[i] !~ /^## Next up *$/) out(list, line[i]); continue }
        if (index(line[i], "The settings of this project alone: they win ") == 1 || line[i] == ENVIRON["OLD_WORDS"]) continue
        k = key(line[i])
        if (k == "") {
          if (!(taken && blank(line[i]) && gap[rules] != "")) out(rules, line[i])  # not two blank lines where a setting was
          taken = 0
          continue
        }
        taken = 1
        j = last_below(line, i, NR)
        if (k != "Merge" && times[k] == 1 && j == i && (k in says) && says[k] != "" && says[k] == value(line[i]) &&
            !(k == "Worker model" && !("Lead model" in times)) && !(both && k ~ / (model|effort)$/)) {
          if (k == "Lead model" && ("Worker model" in times)) print "- Lead model:" > own
          continue
        }
        for (; i <= j; i++) print line[i] > own
        i = j
      }
    }' "$work/old"
}

# settings_of <file>: how many of its lines set something.
settings_of() { awk "$awk_lib"' !next_up && key($0) != "" && value($0) != "" { n++ } END { print n + 0 }' "$1"; }

# all_kept: whether each line of $work/old is in what will be this project's file, in its notes or in the
# shared file, but for the words below the title and the heading of the list.
all_kept() {
  local files=("$work/own") file
  for file in "$notes" "$shared"; do [[ ! -e $file ]] || files+=("$file"); done
  OLD=$work/old OLD_WORDS=$old_words awk "$awk_lib"'
    function plain(line,   k) { k = key(line); return k == "" ? line : "- " k ": " value(line) }
    { there[plain($0)] = 1 }
    END {
      while ((getline text < ENVIRON["OLD"]) > 0) {
        n++
        if (blank(text) || text == ENVIRON["OLD_WORDS"] || text ~ /^## Next up *$/ || index(text, "The settings of this project alone: they win ") == 1) continue
        if (!(plain(text) in there)) exit 1
      }
      exit !n
    }' "${files[@]}"
}

# back_up <file>: keeps $work/old, a copy of it, never over an earlier one that differs.
back_up() {
  local n=1 to
  to="$backups/$(basename "$1" .md)"
  [[ $1 != "$shared" ]] || to="$data/backup/settings"
  backup="$to.md"
  while [[ -e $backup ]] && ! cmp -s "$work/old" "$backup"; do n=$((n + 1)); backup="$to.$n.md"; done
  [[ ! -e $backup ]] || return 0
  mkdir -p "$(dirname "$to")"
  half="$backup.new-$$"
  { cat "$work/old" >"$half" && cmp -s "$work/old" "$half"; } || die "couldn't keep a copy of $1 in $(dirname "$to"), so it stays as it is"
  mv -f "$half" "$backup"; half=""
}

# with_moved <notes> <new>: makes <new>: those notes, with $work/rules and $work/list in them.
with_moved() {
  : >"$2"
  if [[ -e $1 ]]; then cat "$1" >"$2" || die "couldn't copy $1, so nothing was changed"; fi
  start_file "$2" "$notes"
  if [[ -s $work/rules ]]; then insert "$2" "$work/rules" once; fi
  if [[ -s $work/list ]]; then insert "$2" "$work/list" list once; fi
}

# move_notes: puts $work/rules and $work/list in the notes. If this session did so before, and then the
# project's file had changed, it starts again from the notes as they were before, in $work/base. So they
# end up as after one move of the last file: nothing doubled, all in order. $moved is false if someone else
# is writing in the notes. Never call this in a condition: bash would then go on after an error in it.
move_notes() {
  local now="$work/now"
  moved=false
  : >"$now"
  if [[ -e $notes ]]; then cat "$notes" >"$now"; fi
  if [[ ! -e $work/mine ]] || ! cmp -s "$now" "$work/mine"; then cat "$now" >"$work/base"; fi
  with_moved "$work/base" "$work/next"
  if ! cmp -s "$now" "$work/next"; then
    if [[ -e $notes ]]; then if ! put "$work/next" "$notes" "$now"; then return; fi
    else put "$work/next" "$notes"; fi
  fi
  cat "$work/next" >"$work/mine"
  moved=true
}

# tidy: leaves only settings in this project's file, without those that the shared file says the same
# of. In an order that loses nothing wherever it stops, and that can be done again: first a
# copy, then the notes, and last the file itself, if it's still what was read. Says what it did in $did.
tidy() {
  local dry=${1:-} tries=0 before after backup="" to moved
  did=""
  [[ -s $own ]] || return 0
  while :; do
    cat "$own" >"$work/old"
    split_own
    before=$(settings_of "$work/old")
    after=$(settings_of "$work/own")
    [[ -s $work/rules || -s $work/list || $before != "$after" ]] || return 0
    if [[ -n $dry ]]; then did="would tidy up $own, and keep a copy in $backups"; return 0; fi
    if [[ -z $lock ]]; then take_lock; continue; fi  # and look again, now that nobody else writes
    # A file that has to stay as it is keeps its rules too: in both places, they would drift apart.
    to=$(target_of "$own") || exit 1
    [[ -w $to && -w $(dirname "$to") ]] || die "can't write $to, so it stays as it is"
    back_up "$own"
    moved=true
    if [[ -s $work/rules || -s $work/list || -e $work/mine ]]; then move_notes; fi
    if $moved; then
      all_kept || die "something of $own would be lost, so it stays as it is. Please report this"
      if put "$work/own" "$own" "$work/old"; then break; fi
    fi
    (( ++tries < 20 )) || die "$own keeps changing, so it wasn't tidied up"
  done
  did="tidied up $own"
  if [[ -s $work/rules || -s $work/list ]]; then did+=": its rules and \"Next up\" are in $notes now"; fi
  if [[ $before != "$after" ]]; then did+="; $((before - after)) of its settings are the same for all projects, and only there now"; fi
  did+=". As it was: $backup"
}

# carry <dry, or nothing> <file>...: where a Worker model is from before, and so for leads too, writes that down as Lead model, with
# what is indented below it. Nobody's leads change with that, and each can then be changed without the other. A file that isn't
# there, or can't be read or written, stays as it is: it means the same, and its turn comes the next time.
carry() {
  local dry=$1 file to; shift
  for file in "$@"; do
    [[ -e $file ]] || continue
    if [[ ! -r $file ]]; then echo "settings.sh: can't read $file, so it stays as it is for now" >&2; continue; fi
    if ! is_older "$file" || [[ -z $(value_in "$file" "Worker model") ]]; then continue; fi
    if [[ -n $dry ]]; then echo "would set Lead model in $file to what Worker model says there, which is for workers only now"; continue; fi
    to=$(target_of "$file") || exit 1
    if [[ ! -w $to || ! -w $(dirname "$to") ]]; then
      echo "settings.sh: can't write $to, so there Worker model stays for leads too for now" >&2; continue
    fi
    take_lock
    cat "$file" >"$work/old"
    back_up "$file"
    rewrite "$file" '
      { line[NR] = $0; is_it[NR] = (!next_up && key($0) == "Worker model") }
      !next_up && key($0) == "Lead model" { done = 1 }  # another session was here first
      END {
        for (i = 1; i <= NR; i++) {
          if (is_it[i] && !done++) {
            print "- Lead model:" substr(line[i], length("- Worker model:") + 1)
            for (j = i + 1; j <= last_below(line, i, NR); j++) print line[j]
          }
          print line[i]
        }
      }'
    echo "Worker model is for workers only now, so $file has a line for leads too: - Lead model: $(value_in "$file" "Lead model"). As it was: $backup"
  done
}

# read_untidied: for what may not write at all: $notes is a copy that has the rules of an older file too.
read_untidied() {
  tidy dry
  [[ -n $did ]] || return 0
  with_moved "$notes" "$work/view"
  notes="$work/view"
}

# tidy_to_read: for what only reads. If the file can't be tidied up, as with a read-only one, this says so
# and goes on, with $notes a copy that has its rules and its list too.
tidy_to_read() {
  local view="$work/view"
  tidy dry
  [[ -n $did ]] || return 0
  if "${BASH_SOURCE[0]}" --project "$project" tidy >/dev/null; then return; fi
  echo "settings.sh: $own couldn't be tidied up. All of it still counts" >&2
  with_moved "$notes" "$view"
  notes=$view
}

# --- What it prints ---

# row <Key>: its line of the table.
row() {
  local value from default values allowed where note="" elsewhere
  in_force "$1"
  about "$1"
  case $from in
    project)
      where="**this project**"
      elsewhere=$([[ $1 == Merge ]] || value_in "$shared" "$1")
      if [[ -n $elsewhere && $elsewhere != "$value" ]]; then where+=" (all others: $elsewhere)"; fi ;;
    shared) where="all projects" ;;
    default) where="default" ;;
  esac
  if [[ -n $value ]] && ! is_allowed "$1" "$value"; then note=" (wrong: it can be $values)"; fi
  elsewhere=$(passed_over "$1" | paste -sd, -)
  [[ -z $elsewhere ]] || note+=" ($elsewhere)"
  echo "| $1 | ${value:-not set}$note | $where | ${default:-not set} |"
}

show() {
  local k value from rules files=("$shared" "$own" "$data/projects/notes/$project.md")
  echo "Settings of $project"
  echo
  echo "| Setting | In force | From | Default |"
  echo "|---|---|---|---|"
  for k in "${keys[@]}"; do
    in_force "$k"
    [[ $k == Agent && $from == default ]] || row "$k"  # there is only one so far
  done
  if [[ -n $(value_in "$shared" Merge) ]]; then
    printf '\nMerge in %s does nothing: who merges is set in each project.\n' "$shared"
  fi
  rules=$(more_in "$own"); [[ -z $rules ]] || printf '\nMore about the settings of this project:\n\n%s\n' "$rules"
  rules=$(more_in "$shared"); [[ -z $rules ]] || printf '\nMore about the settings for all projects:\n\n%s\n' "$rules"
  rules=$(rules_in "$shared"); [[ -z $rules ]] || printf '\nRules for all projects:\n\n%s\n' "$rules"
  rules=$(rules_in "$notes"); [[ -z $rules ]] || printf '\nRules for this project:\n\n%s\n' "$rules"
  rules=$(next_items); [[ -z $rules ]] || printf '\nNext up:\n\n%s\n' "$rules"
  printf '\nFiles:\n'
  for k in "${files[@]}"; do [[ ! -e $k ]] || echo "- $k"; done
}

# in_short [--rules]: what decides about reviews and merges, in one line, for a coordinator at the moment it decides.
# Short, as it reads this each time. The rules can have an exception, so before a merge it gets all of them too.
in_short() {
  local value from line rules
  read_untidied
  in_force Review; line="Review $value"
  [[ $value != none ]] || line+=" (no agent reviews)"
  in_force Merge
  if [[ $value == me ]]; then line+=" · Merge me: the coordinator merges, without waiting for the user"
  else line+=" · Merge you: the user merges, or says that it can be"; fi
  in_force PRs; line+=" · PRs $value"
  rules=$({ more_in "$own"; more_in "$shared"; rules_in "$notes"; rules_in "$shared"; } | as_items)
  if [[ -z $rules ]]; then echo "in force now: $line"
  elif [[ ${1:-} == --rules ]]; then printf '%s\n' "in force now: $line" "and the user's rules, where one can make an exception:" "$rules"
  else echo "in force now: $line · and $(wc -l <<<"$rules" | tr -d ' ') of the user's rules: settings.sh show"; fi
}

# in_words <Key> <value>: what that value means, for the user, with the value first where it's one to say.
in_words() {
  local default values allowed
  about "$1"
  if [[ -n $2 ]] && ! is_allowed "$1" "$2"; then echo "$2: wrong, it can be $values"; return; fi
  case $1:$2 in
    Review:skim) echo "skim: a quick look for major problems" ;;
    Review:thorough) echo "thorough: a full code review" ;;
    Review:none) echo "none: you review it yourself" ;;
    Merge:you) echo "you: you merge" ;;
    Merge:me) echo "the coordinator: it merges by itself" ;;
    PRs:single) echo "single: one per task" ;;
    PRs:stacked) echo "stacked: small ones that build on each other" ;;
    Workers:none) echo "no limit: on leads and workers" ;;
    Workers:*) echo "$2: leads and workers together" ;;
    Permissions:auto) echo "auto: only risky steps are checked" ;;
    Permissions:manual) echo "manual: you approve each step" ;;
    Permissions:acceptEdits) echo "acceptEdits: edits run, commands ask" ;;
    "Compact at:"|"Compact at:default") echo "not set: your own /autocompact decides" ;;
    "Compact at:"*) echo "$2: its chat is summarized near $2 tokens" ;;
    Animations:on) echo "on: the report and usage move" ;;
    Animations:off) echo "off: the report and usage stand still" ;;
    "Message color:off") echo "off: your messages have no color" ;;
    "Message color:theme") echo "theme: a tint that fits herdr's theme" ;;
    "Message color:"*) echo "$2: behind your own messages" ;;
    *) echo "$2" ;;
  esac
}

# together <model, or nothing> <effort, or nothing>: both in words, or nothing.
together() {
  local model=${1#default} effort=${2#default}
  if [[ -n $effort ]]; then echo "${model:-default model}, effort $effort"; else echo "$1"; fi
}
# role_row <Role>: its line for the user: the model and the effort in one, as each is short.
role_row() {
  local key value from model effort where=default words others tool="Claude Code"
  [[ $(runs_on "$1") == claude ]] || tool=$(runs_on "$1")
  for key in "$1 model" "$1 effort"; do
    in_force "$key"
    if [[ -n $value ]] && ! is_allowed "$key" "$value"; then value=$(in_words "$key" "$value"); fi
    if [[ $key == *" model" ]]; then model=$value; else effort=$value; fi
    if [[ $from == project ]]; then where="this project"; elif [[ $from == shared && $where == default ]]; then where="all projects"; fi
  done
  words=$(together "$model" "$effort")
  if [[ $where == "this project" ]]; then
    others=$(together "$(counts_in "$shared" "$1 model")" "$(counts_in "$shared" "$1 effort")")
    if [[ -n $others && $others != "$words" ]]; then where+=" (others: $others)"; fi
  fi
  case $model:$effort in
    *": wrong, "*) ;;
    : | :default) words="not set: $tool's own default" ;;
    default: | default:default) words="default: $tool's own" ;;
    auto:*) words="auto: picked for each topic${effort:+, effort $effort}" ;;
    *: | *:default) words+=", at its default effort" ;;
  esac
  others=$(passed_over "$1 model")
  [[ -n $others ]] || others=$(passed_over "$1 effort")
  [[ -z $others ]] || words+=". ${others%%$'\n'*}"
  printf '%s\t%s\t%s\n' "$1 model" "${words//$'\t'/ }" "${where//$'\t'/ }"
}

# rows: for the user, a line per setting: its name, its value in words and where it's from, with tabs between.
rows() {
  local k value from where others role part label said_so
  for k in "${keys[@]}"; do
    if of_role "$k"; then [[ $part == effort ]] || role_row "$role"; continue; fi
    in_force "$k"
    [[ $k != Agent || $from != default ]] || continue
    label_of "$k"
    if $is_shared && [[ $k == Merge ]]; then printf '%s\t%s\t%s\n' "$label" "set in each project" "each project"; continue; fi
    case $from in
      project)
        where="this project"
        others=$([[ $k == Merge ]] || value_in "$shared" "$k")
        said_as "$k" "$others"
        if [[ -n $others && $others != "$value" ]]; then where+=" (others: $said_so)"; fi ;;
      shared) where="all projects" ;;
      default) where="default" ;;
    esac
    printf '%s\t%s\t%s\n' "$label" "$(in_words "$k" "${value//$'\t'/ }")" "${where//$'\t'/ }"
  done
}

# as_items: the rules on stdin, each on one line that starts with "- ", without headings.
as_items() {
  awk '
    function flush() { if (item != "") print "- " item; item = "" }
    /^[ \t]*$/ { gap = 1; next }
    /^#+ / { flush(); next }
    {
      text = $0; sub(/^[ \t]+/, "", text)
      if (text == $0 && (gap || text ~ /^([-*+]|[0-9]+[.)]) /)) flush()
      gap = 0
      if (item == "") sub(/^[-*+] /, "", text)
      item = item == "" ? text : item " " text
    }
    END { flush() }'
}

# For awk in the C locale, where some count bytes and others characters.
wide_lib='
  BEGIN { bytes = length("\303\251") > 1 }
  function wide(text) { if (bytes) gsub(/[\200-\277]/, "", text); return length(text) }
  # fold(text, max, out): the text in lines of at most max, in out[1..]. How many. A word that is
  # longer is only broken with `hard`.
  function fold(text, max, out, hard,   n, words, i, w, line, m, piece) {
    split("", out)
    n = split(text, words, / +/); line = ""; m = 0
    for (i = 1; i <= n; i++) {
      w = words[i]
      if (line != "" && wide(line " " w) > max) { out[++m] = line; line = "" }
      while (hard && wide(w) > max) {
        piece = length(w)
        while (wide(substr(w, 1, piece)) > max || (bytes && substr(w, piece + 1, 1) ~ /[\200-\277]/)) piece--
        out[++m] = substr(w, 1, piece); w = substr(w, piece + 1)
      }
      line = line == "" ? w : line " " w
    }
    if (line != "" || !m) out[++m] = line
    return m
  }
'

# For the chat, where the user may be on the phone: a narrow table.
chat_table() {
  printf '| Setting | Value | From |\n|---|---|---|\n'
  rows | awk -F '\t' '{ gsub(/\|/, "\\|"); if ($3 ~ /^this project/) sub(/^this project/, "**this project**", $3); print "| " $1 " | " $2 " | " $3 " |" }'
}
# Each rule cut to about two lines on a phone.
chat_items() {
  as_items | LC_ALL=C awk "$wide_lib"'{ n = fold($0, 110, out); print out[1] (n > 1 ? " …" : "") }'
}

# For a terminal: in columns, within 80.
terminal_table() {
  { printf 'Setting\tValue\tFrom\n'; rows; } | LC_ALL=C awk -F '\t' "$wide_lib"'
    function pad(text, to) { return sprintf("%s%" (to - wide(text)) "s", text, "") }
    {
      a = fold($2, 39, value, 1); b = fold($3, 20, from, 1)
      # Better broken before the "(" than in it.
      if (b > 1 && (at = index($3, " ("))) {
        b = fold(substr($3, at + 1), 20, rest, 1); from[1] = substr($3, 1, at - 1)
        for (i = 1; i <= b; i++) from[i + 1] = rest[i]
        b++
      }
      for (i = 1; i <= a || i <= b; i++) {
        line = pad(i == 1 ? $1 : "", 19) pad(i <= a ? value[i] : "", 41) (i <= b ? from[i] : "")
        sub(/ +$/, "", line)
        print (NR == 1 ? "# " : "") line
      }
    }'
}
terminal_items() {
  as_items | LC_ALL=C awk "$wide_lib"'{ n = fold(substr($0, 3), 78, out); for (i = 1; i <= n; i++) print (i == 1 ? "- " : "  ") out[i] }'
}

# for_people <chat|terminal>: the settings and the rules, and how to change them. Headings start with "# ".
for_people() {
  local whose="$project" items
  ! $is_shared || whose="all your projects"
  printf '# Settings of %s\n\n' "$whose"
  "$1_table"
  if [[ -n $(value_in "$shared" Merge) ]]; then
    printf '\nMerge for all projects does nothing: who merges is set in each project.\n'
  fi
  items=$({ more_in "$own"; more_in "$shared"; } | "$1_items"); [[ -z $items ]] || printf '\n# More about these settings\n\n%s\n' "$items"
  items=$(rules_in "$shared" | "$1_items"); [[ -z $items ]] || printf '\n# Rules for all projects\n\n%s\n' "$items"
  items=$(rules_in "$notes" | "$1_items"); [[ -z $items ]] || printf '\n# Rules for this project\n\n%s\n' "$items"
  if [[ $1 == chat ]]; then
    printf '\nTo change something, say what you want changed, such as "review more thoroughly", and add "in this project" if it is only for this one.\n'
  else
    printf '\nTo change them: coh settings in a terminal, or say in Claude what to change.\n'
  fi
}

# one_line <text>: a line break in it would start a line of its own, perhaps a setting.
one_line() { printf '%s' "$1" | tr '\r\n' '  '; }

# is_idea <line>: whether it's plain to see that it's an idea or an open question, and no rule.
is_idea() {
  local text question='([?][ )!.]*|^["'"'"'].*[?]["'"'"'])$' named='^(ideas?|question|open questions?|to ?do|later|next up) *:' begins='^(maybe|perhaps|some ?day|should we|could we|what if|what about)([^a-z]|$)'
  text=$(tr '[:upper:]' '[:lower:]' <<<"$1")
  [[ $text =~ $question || $text =~ $named || $text =~ $begins ]]
}

# check_value <Key> <value>: ends here if it can't be set to that. $note is what else to know.
check_value() {
  local values default allowed role part said kind on model="" effort="" value from label
  note=""
  about "$1"
  label_of "$1"
  reads_as "$1" "$2" || die "$label can be $values, not: $2"
  if [[ "$1" == "Compact at" && $2 != default ]]; then
    use_agent "$coordinator_agent"
    on=${2%[kK]}; [[ $on == "$2" ]] || on=$((on * 1000))
    (( on >= agent_least_compact )) || die "$1 can be $((agent_least_compact / 1000))k tokens or more, not: $2"
  fi
  of_role "$1" || return 0
  # Both files are looked at while it's set: not half of it, then.
  for on in "$own" "$shared"; do [[ ! -e $on || -r $on ]] || die "can't read $on, so nothing was changed"; done
  on=$(runs_on "$role")
  split_mark "$2"
  [[ $said == "$2" || $kind == "$on" ]] || die "$1 can't be for $kind, as that role runs on $on: set Agent first"
  if [[ $part == effort ]]; then effort=$said; else split_words "$said"; fi
  # The other of the two counts too, as not every model has every effort.
  if [[ -z $model ]]; then now_is "$role model"; model=$value; fi
  if [[ -z $effort ]]; then now_is "$role effort"; effort=$value; fi
  if [[ $model == auto || $model == default ]]; then model=""; fi
  if [[ $effort == default ]]; then effort=""; fi
  use_agent "$on" || die "nothing was set"
  note=$(agent_check_model "$model" "$effort") || die "$note"
}
# now_is <Key>: as in_force. With --shared, what counts where a project has none of its own.
now_is() { if $is_shared; then value=$(counts_in "$shared" "$1") from=shared; else in_force "$1"; fi; }

# from_when <Key>: from when a change of it counts, for those that don't count at once.
from_when() {
  local value from
  case $1 in
    "Coordinator "*)
      echo "it counts once the coordinator is restarted: close its Claude, and run coh resume in a terminal"
      now_is "Coordinator model"
      [[ $1 != "Coordinator model" || ( -n $value && $value != default ) ]] || echo "but without a model of its own, a coordinator that is resumed keeps the one its conversation had" ;;
    "Lead "*) echo "it counts for leads started from now on" ;;
    "Worker "*) echo "it counts for workers started from now on, not for leads: those have Lead ${1#* }" ;;
  esac
}

# can_start <Key>: the queued topics that have a place now, after a change of the limit on busy agents: no lead's turn ends
# then, which would tell the coordinator. Only of the repo this runs in, as another one's can't be found by its name.
can_start() {
  [[ $1 == Workers && $(basename "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")") == "$project" ]] || return 0
  "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh-kickoff/queue.sh" --next 2>/dev/null || true
}

# set_value <Key> <value>: one setting, already checked.
set_value() {
  local role part said kind new=$2 differs more
  if of_role "$1"; then
    split_mark "$new"
    if [[ $said == "$new" ]]; then kind=$(runs_on "$role"); fi
    # Claude Code's have no name, whatever else there is some day.
    new=$said; [[ $kind == claude ]] || new+=" ($kind)"
    if $is_shared; then part_lines "$shared" "$role"; else part_lines "$own" "$role"; fi
  fi
  if $is_shared; then
    set_line "$shared" "$1" "$new"
    echo "set for all projects: - $1: $new"
    # An older Worker model there is for leads too.
    if of_role "$1"; then read_part "$own" "$1"; differs=$said; [[ -z $said || $kind == claude ]] || differs+=" ($kind)"
    else differs=$(value_in "$own" "$1"); fi
    [[ -z $differs || $differs == "$new" ]] || echo "but $project has its own, which counts there: - $1: $differs. To follow the shared one: settings.sh remove '$1'"
    return
  fi
  # More about it than a value, such as an exception, keeps its line.
  more=$(more_in "$own" | count_of "$1") || die "couldn't read $own, so it stays as it is"
  if ! $exact && [[ $1 != Merge && $more == 0 && $(value_in "$shared" "$1") == "$new" ]]; then
    drop_line "$own" "$1"
    echo "set: - $1: $new, as for all projects. So $project has no line of its own, and follows the shared one from now on"
  else
    set_line "$own" "$1" "$new"
    echo "set for $project: - $1: $new"
  fi
}

# change <Key> <value>: what `set` does with a setting, checked first, unless it is $checked. $note is what else to know.
# If $exact, it's what was there before: unchecked, and with a line of its own even if it's the same as for all projects.
exact=false checked=false note=""
change() {
  local role part said kind model="" effort="" mark
  if $is_shared && [[ $1 == Merge ]]; then die "who merges is set in each project, never for all at once: leave out --shared"; fi
  $exact || $checked || check_value "$1" "$2"
  if of_role "$1"; then if $is_shared; then carry "" "$shared"; else carry "" "$own"; fi; fi
  take_lock
  split_mark "$2"
  if of_role "$1" && [[ $part == model ]] && split_words "$said" && [[ -n $effort ]]; then
    mark=${2#"$said"}
    set_value "$1" "$model$mark"
    set_value "$role effort" "$effort$mark"
  else set_value "$1" "$2"; fi
}

# take_out <file> <Key>: what `remove` does with a setting. $work/dropped has what is gone.
take_out() {
  local role part
  if of_role "$2"; then carry "" "$1"; fi
  take_lock
  if of_role "$2"; then part_lines "$1" "$role"; fi
  drop_line "$1" "$2"
}

# --- For the table ---

# has_more <file> <Key>: whether it says more about that setting than a value, such as an exception.
has_more() { local n; n=$(more_in "$1" | count_of "$2") || die "couldn't read $1"; [[ $n != 0 ]]; }

# pick <Key> <value> [<below> [<below>]]: a flip in the table. What counts without a line of its own gets none, so that it follows
# what it's the same as, also when that changes. But who merges is written down: it's decided then. A model can have its effort
# behind it. A new line goes above the item that starts with <below>, and one for that effort above the second.
pick() {
  local role part said kind model="" effort="" mark whose
  note=""
  split_mark "$2"
  if of_role "$1" && [[ $part == model ]] && split_words "$said" && [[ -n $effort ]]; then
    mark=${2#"$said"} whose=$role
    check_value "$1" "$2"
    checked=true
    flip "$1" "$model$mark" "${3:-}"
    flip "$whose effort" "$effort$mark" "${4:-}"
  else flip "$1" "$2" "${3:-}"; fi
  [[ -z $note ]] || echo "$note"
}
flip() {
  local file=$own plain value="" default values allowed below=$3
  if $is_shared; then file=$shared; fi
  if ! $is_shared && [[ $1 != Merge ]]; then value=$(counts_in "$shared" "$1") || die "couldn't read $shared"; fi
  about "$1"
  plain=${value:-${default:-default}}
  if [[ $2 != "$plain" || $1 == Merge ]] || has_more "$file" "$1"; then change "$1" "$2" >/dev/null
  else take_out "$file" "$1" >/dev/null; fi
}

# back <Key> <now> <before> <below>, and the same again for the next: undoes a pick. <now> is the value that it left there and
# <before> the one to write back, each empty if there is no line, and <below> is how the item below that line started. If anyone
# has changed one of them since, all stay as they are, and it says so.
back() {
  local file=$own value label below parts=("$@")
  if $is_shared; then file=$shared; fi
  take_lock
  while [[ $# -gt 0 ]]; do
    value=$(counts_in "$file" "$1") || die "couldn't read $file"
    label_of "$1"
    if [[ $value != "$3" ]] && { [[ $value != "$2" ]] || { [[ -z $3 ]] && has_more "$file" "$1"; }; }; then
      echo "$label was changed elsewhere meanwhile, so it stays as it is now"
      return
    fi
    shift 4
  done
  set -- "${parts[@]}"
  exact=true
  while [[ $# -gt 0 ]]; do
    value=$(counts_in "$file" "$1") || die "couldn't read $file"
    below=$4
    if [[ $value == "$3" ]]; then :
    elif [[ -z $3 ]]; then take_out "$file" "$1" >/dev/null
    else change "$1" "$3" >/dev/null; fi
    shift 4
  done
}

# help_of <Key> <value>: what the setting does, and that value of it, for who never read the docs, in $help. Without words for
# the value, they are for any. One line in a pane of 110 columns: 107 characters.
help_of() {
  local role part
  help=""
  case $1 in
    Review)
      help="How agents check a topic before you see it."
      case $2 in
        none) help+=" none: they don't, so you review it yourself." ;;
        skim) help+=" skim: a quick look, for major problems only." ;;
        thorough) help+=" thorough: a full code review, which costs more tokens." ;;
      esac ;;
    Merge)
      help="Who merges a pull request."
      case $2 in
        you) help+=" you: on GitHub, or by telling the coordinator to." ;;
        me) help+=" the coordinator: it does by itself, once review and CI pass." ;;
      esac ;;
    PRs)
      help="How a topic becomes pull requests."
      case $2 in
        single) help+=" single: one for each topic." ;;
        stacked) help+=" stacked: several small ones, each built on the last." ;;
      esac ;;
    Permissions)
      help="What agents may do without asking."
      case $2 in
        auto) help+=" auto: ordinary steps run, and risky ones are checked." ;;
        manual) help+=" manual: nothing, you approve each step." ;;
        acceptEdits) help+=" acceptEdits: they change files, but ask before commands." ;;
      esac ;;
    Workers) help="How many leads and workers may be busy at once. The rest wait. Fewer save tokens, more get done sooner." ;;
    "Compact at") help="How long the coordinator's chat gets, in tokens, before it's summarized. default: your own /autocompact." ;;
    Animations)
      help="Whether the report and usage panes move."
      case $2 in
        on) help+=" on: what works has a spinner." ;;
        off) help+=" off: they stand still, which costs the computer a little less." ;;
      esac ;;
    "Message color")
      help="The background of your own messages in Claude's chat."
      case $2 in
        off) help+=" off: none." ;;
        theme) help+=" theme: a tint that follows herdr's theme." ;;
        *-light) help+=" $2: for a light terminal." ;;
        "") ;;
        *) help+=" $2: for a dark terminal." ;;
      esac ;;
    *)
      of_role "$1" || return 0
      case $part:$role in
        model:Coordinator) help="The model of the coordinator, the one you talk to." ;;
        model:Lead) help="The model of leads. Each has one topic, and does the work." ;;
        model:Worker) help="The model of workers, who help a lead with parts of its topic." ;;
        effort:Coordinator) help="How long the coordinator thinks. More costs more tokens." ;;
        effort:Lead) help="How long leads think. More costs more tokens." ;;
        effort:Worker) help="How long workers think. More costs more tokens." ;;
      esac
      case $2 in
        auto) help+=" auto: picked for each topic." ;;
        *) help+=" default: whatever $tool is set to." ;;
      esac ;;
  esac
}

# when_of <Key>: from when a change counts, in $when, and in $restart whether something has to be started again first.
when_of() {
  local again="close its Claude, then run coh resume in a terminal."
  restart=false
  case $1 in
    Review) when="Counts from the next review." ;;
    Merge) when="Counts from the next pull request that is ready." ;;
    PRs) when="Counts for topics started from now on." ;;
    Workers) when="Counts from the next lead or worker." ;;
    Permissions) when="Counts for each session from its next start. The coordinator: close its Claude, then run coh resume." restart=true ;;
    "Coordinator "*|"Compact at") when="Counts once the coordinator restarts: $again" restart=true ;;
    "Lead "*) when="Counts for leads started from now on." ;;
    "Worker "*) when="Counts for workers started from now on." ;;
    Animations) when="Counts within seconds." ;;
    "Message color") when="Counts for each session once it restarts." restart=true ;;
    *) when="" ;;
  esac
}

# choices_of <Key>: the values that the table offers, in $choices. In $typed, what else can be typed, if anything can, and in
# $typing the help for that.
choices_of() {
  local default values allowed role part
  about "$1"
  typed="" typing=""
  case $1 in
    Workers) choices=(none 1 2 3 4 5 6 7 8) typed="a number" typing="Type how many may be busy at once." ;;
    "Compact at") choices=(default 100k 150k 200k 300k 500k) typed="a size" typing="Type a size in tokens, 100k or more." ;;
    *)
      if ! of_role "$1"; then IFS='|' read -ra choices <<<"$allowed"; return; fi
      choices=(default)
      if [[ $part == effort ]]; then read -ra values <<<"${agent_efforts:-}"
      else
        [[ $role == Coordinator ]] || choices+=(auto)
        read -ra values <<<"${agent_models:-}"
        typed="a model" typing="Type a model that isn't in the list, by the name $tool knows it by. An effort can follow: opus xhigh."
      fi
      choices+=(${values[@]+"${values[@]}"}) ;;  # the bash of macOS has no empty lists
  esac
}

# line_in <what lines_of printed> <Key>: what it says of that one, in $more and $below.
line_in() {
  local rest=$'\n'$1
  more="" below=""
  [[ $rest == *$'\n'"$2"$'\t'* ]] || return 0
  rest=${rest#*$'\n'"$2"$'\t'}; rest=${rest%%$'\n'*}
  more=${rest%%$'\t'*} below=${rest#*$'\t'}
}

# table: all that the table shows, in lines with tabs between:
#   file <path>                 one that it depends on
#   project <name>              not outside a project
#   setting <Key> <name> <part> <this project's own value> <the shared one> <default> <flags> <from when it counts> <its values, in words>
#   place <below> <below>       how the item below its line starts, in this project's file and in the shared one, for pick and back
#   type <what> <help>          the last setting takes a value that is typed, too
#   choice <value> <as the user knows it> <help>      one for each that it offers, and one without a value for any other
#   rule <all or project> <the user's own rule>
#   end                         without it, something went wrong
# The flags: `own-wrong` and `shared-wrong` for a value that it can't have, `restart` if a change counts only after one,
# `alone` for what is set in each project, and `own-more` and `shared-more` for a line that says more than a value, which stays
# whatever the value. A setting with one choice is only shown.
table() {
  local own_lines="" shared_lines more below places k label part role said_so choices typed typing when restart help tool on asked_agent="" mine theirs flags allowed values default line shown_role
  printf 'file\t%s\n' "$shared" "$own" "$data/projects/notes/$project.md"
  shared_lines=$(lines_of "$shared") || die "couldn't read $shared"
  if ! $is_shared; then
    printf 'project\t%s\n' "$project"
    own_lines=$(lines_of "$own") || die "couldn't read $own"
  fi
  for k in "${keys[@]}"; do
    [[ $k != Agent ]] || continue  # the roles have it
    label_of "$k"
    shown_role=""
    if of_role "$k"; then
      shown_role=$role label=$role
      on=$(runs_on "$role") || die "couldn't read the settings"
      if [[ $on != "$asked_agent" ]]; then
        agent_models="" agent_efforts=""
        if has_agent "$on"; then use_agent "$on"; fi
        asked_agent=$on
        tool=$on; [[ $on != claude ]] || tool="Claude Code"
      fi
      # Only one agent works so far, so there is nothing to choose.
      if [[ $part == model ]]; then
        printf 'setting\t%s tool\t%s\ttool\t\t\t%s\t\t\t\n' "$role" "$role" "$tool"
        case $role in Coordinator) line="the coordinator runs" ;; Lead) line="leads run" ;; *) line="workers run" ;; esac
        printf 'choice\t%s\t%s\tThe program that %s in. %s is the only one that works so far.\n' "$tool" "$tool" "$line" "$tool"
      fi
    else part=""; fi
    about "$k"
    mine="" theirs=""
    if ! $is_shared; then mine=$(counts_in "$own" "$k") || die "couldn't read $own"; fi
    if [[ $k != Merge ]]; then theirs=$(counts_in "$shared" "$k") || die "couldn't read $shared"; fi
    choices_of "$k"
    when_of "$k"
    flags=""
    [[ -z $mine ]] || is_allowed "$k" "$mine" || flags+=" own-wrong"
    [[ -z $theirs ]] || is_allowed "$k" "$theirs" || flags+=" shared-wrong"
    ! $restart || flags+=" restart"
    [[ $k != Merge ]] || flags+=" alone"
    line_in "$own_lines" "$k"; places=$below
    [[ -z $more ]] || flags+=" own-more"
    line_in "$shared_lines" "$k"; places+=$'\t'$below
    [[ -z $more ]] || flags+=" shared-more"
    printf 'setting\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$k" "$label" "${shown_role:+$part}" \
      "${mine//$'\t'/ }" "${theirs//$'\t'/ }" "${default:-default}" "${flags# }" "$when" "$values"
    [[ $places == $'\t' ]] || printf 'place\t%s\n' "$places"
    [[ -z $typed ]] || printf 'type\t%s\t%s\n' "$typed" "$typing"
    for line in "${choices[@]}" ""; do
      said_as "$k" "$line"
      help_of "$k" "$line"
      printf 'choice\t%s\t%s\t%s\n' "$line" "$said_so" "$help"
    done
  done
  rules_in "$shared" | as_items | sed $'s/\t/ /g; s/^- /rule\tall\t/'
  rules_in "$notes" | as_items | sed $'s/\t/ /g; s/^- /rule\tproject\t/'
  echo end
}

# --- The commands ---

if $is_shared; then
  case "${1:-} ${2:-}" in "get "*|"set "*|"add "*|"remove "*|"path "*|"check "*|"pick "*|"back "*|"show --chat"|"show --terminal") ;; *) usage ;; esac
fi

case ${1:-} in
  path) if $is_shared; then echo "$shared"; else echo "$own"; fi ;;
  files) printf '%s\n' "$shared" "$own" ;;
  tidy)
    [[ $# -eq 1 || ( $# -eq 2 && $2 == --dry-run ) ]] || usage
    tidy "${2:+dry}"
    [[ -z $did ]] || echo "$did" ;;
  carry)
    [[ $# -eq 1 || ( $# -eq 2 && $2 == --dry-run ) ]] || usage
    carry "${2:+dry}" "$shared" "$data"/projects/*.md ;;
  back)
    [[ $# -ge 5 && $(( ($# - 1) % 4 )) -eq 0 ]] || usage
    shift
    for (( i = 1; i <= $#; i += 4 )); do is_setting "${!i}" || usage; done
    back "$@" ;;
  check|pick)
    key=$(key_of "${2:-}")
    if [[ $# -lt 3 || $# -gt 5 || ( $1 == check && $# -ne 3 ) ]] || ! is_setting "$key"; then usage; fi
    new=$(value_of "$key" "$(one_line "$3")")
    if [[ $1 == pick ]]; then
      pick "$key" "$new" "${@:4}"
      # The user changed it, in the table: the coordinator doesn't know.
      ready=$(can_start "$key" | awk 'NR == 1 { first = $2 } END { if (NR) print first (NR > 1 ? " and " NR - 1 " more" : "") }')
      [[ -z $ready ]] || echo "$ready can start now: tell the coordinator"
      exit
    fi
    check_value "$key" "$new"
    [[ -z $note ]] || echo "$note" ;;
  line) [[ $# -eq 1 || ( $# -eq 2 && $2 == --rules ) ]] || usage; in_short "${2:-}" ;;
  now)
    if [[ $# -lt 2 || $# -gt 3 || " ${roles[*]} " != *" $2 "* ]]; then usage; fi
    on=$(runs_on "$2")
    use_agent "$on"
    if [[ $(type -t agent_runs_as) == function ]]; then agent_runs_as "${3:-}"; fi ;;
  table)
    [[ $# -eq 1 ]] || usage
    if ! $in_project && [[ ! -e $own && ! -e $notes ]]; then is_shared=true; fi
    if $is_shared; then notes=/dev/null; else read_untidied; fi
    table ;;
  show)
    [[ $# -le 2 ]] || usage
    case ${2:-} in
      "") tidy_to_read; show; exit ;;
      --chat) ;;
      --terminal) if ! $in_project && [[ ! -e $own && ! -e $notes ]]; then is_shared=true; fi ;;
      *) usage ;;
    esac
    if $is_shared; then own=/dev/null notes=/dev/null; else read_untidied; fi
    if [[ $2 == --chat ]]; then for_people chat | sed 's/^# \(.*\)/**\1**/'
    elif [[ -t 1 && -z ${NO_COLOR:-} && ${TERM:-dumb} != dumb ]]; then for_people terminal | sed $'s/^# \\(.*\\)/\033[1m\\1\033[0m/'
    else for_people terminal | sed 's/^# //'; fi ;;
  get)
    [[ $# -eq 2 ]] || usage
    set -- get "$(key_of "$2")"
    if $is_shared; then value_in "$shared" "$2"
    elif is_setting "$2"; then
      in_force "$2"
      if [[ $value == default ]]; then value=""; fi  # for scripts, that is the same as not set
      if of_role "$2"; then
        while IFS= read -r line; do echo "settings.sh: $2 in the settings of $project: $line, so it doesn't count here" >&2; done < <(passed_over "$2")
      fi
      printf '%s\n' "$value"
    else tidy_to_read; value_in "$notes" "$2"; fi ;;
  set)
    [[ $# -eq 3 && $2 =~ ^[A-Za-z][A-Za-z0-9\ -]*$ ]] || usage
    key=$(key_of "$2") new=$(one_line "$3")
    if is_setting "$key"; then
      change "$key" "$(value_of "$key" "$new")"
      [[ -z $note ]] || echo "$note"
      from_when "$key"
      can_start "$key"
    else
      # A rule with a name, such as Setup.
      if $is_shared; then to=$shared; else tidy; to=$notes; fi
      take_lock
      set_line "$to" "$2" "$new"
      echo "set: - $2: $new"
    fi ;;
  add)
    sure=false
    if [[ ${2:-} == --rule ]]; then sure=true; set -- add "${@:3}"; fi
    [[ $# -eq 2 && -n $2 ]] || usage
    line=$(one_line "$2")
    if ! $sure && is_idea "$line"; then
      die "that reads like an idea or an open question, and a rule is only what holds from now on. So nothing was added. For the list: settings.sh next add '...'. If it is a rule: settings.sh $(! $is_shared || echo "--shared ")add --rule '...'"
    fi
    # A setting, said as a rule.
    name=$(key_of "${line%%:*}") said=${line#*:}
    said=$(value_of "$name" "${said#"${said%%[! ]*}"}")
    if [[ $line == *:* ]] && is_setting "$name"; then
      # The models and efforts always: a rule that reads like one of them would never count, and nobody would know.
      if reads_as "$name" "$said" || of_role "$name"; then
        call=(--project "$project"); ! $is_shared || call+=(--shared)
        rm -rf "$work"
        exec "${BASH_SOURCE[0]}" "${call[@]}" set "$name" "$said"
      fi
      ! $is_shared || die "that reads like the setting $name: use set, or start the rule with another word"
    fi
    if $is_shared; then to=$shared; else tidy; to=$notes; fi
    take_lock
    printf '%s\n' "- $line" >"$work/line"
    insert "$to" "$work/line"
    if $is_shared; then echo "added for all projects: - $line"; else echo "added for $project: - $line"; fi ;;
  remove)
    [[ $# -eq 2 ]] || usage
    set -- remove "$(key_of "$2")"
    if $is_shared; then
      to=$shared name=$(key_of "${2%%:*}")
      if [[ $2 == *:* ]] && is_setting "$name"; then die "that is a setting: settings.sh --shared remove '$name'"; fi
    elif is_setting "$2"; then to=$own
    else tidy; to=$notes; fi
    take_out "$to" "$2"
    if is_setting "$2"; then in_force "$2"; echo "removed: $2. In force in $project now: ${value:-not set} ($from)"; from_when "$2"; can_start "$2"
    elif [[ -s $work/dropped ]]; then echo "removed: $2"
    else die "no rule there is: $2. Give the whole line as it is there, without the dash"; fi
    if [[ $(wc -l <"$work/dropped") -gt 1 ]]; then echo "with all of this:"; cat "$work/dropped"; fi ;;
  next)
    if [[ $# -eq 1 ]]; then tidy_to_read; else tidy; fi
    items=$(next_items)
    case ${2:-} in
      "") [[ $# -eq 1 ]] || usage
        echo "${items:-nothing next up}" ;;
      add) [[ $# -eq 3 && -n $3 ]] || usage
        item=$(one_line "$3")
        take_lock
        printf '%s\n' "- $item" >"$work/line"
        insert "$notes" "$work/line" list
        echo "next up: $item" ;;
      remove) [[ $# -eq 3 && $3 =~ ^[1-9][0-9]*$ ]] || usage
        gone=$(awk -v n="$3" 'index($0, n ". ") == 1' <<<"$items")
        [[ -n $gone ]] || die "no item $3 next up"
        take_lock
        ITEM=$3 rewrite "$notes" '
          { line[NR] = $0; if (next_up && /^- / && ++n == ENVIRON["ITEM"] + 0) it = NR }
          END {
            j = last_below(line, it, NR)
            for (i = 1; i <= NR; i++) if (i < it || i > j) print line[i]
          }'
        echo "removed: $gone" ;;
      *) usage ;;
    esac ;;
  *) usage ;;
esac
