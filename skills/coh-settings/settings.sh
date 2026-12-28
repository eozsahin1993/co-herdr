#!/usr/bin/env bash
# Show and change the coordinator's settings: one line per setting, "- Key: value".
#
#   settings.sh show                 all of it: each setting in force, the user's rules, "Next up", and what to ask
#   settings.sh get <Key>            a setting's value in force
#   settings.sh set <Key> <value>    set it for this project alone
#   settings.sh remove <Key>         take this project's own one out: the shared one counts again
#   settings.sh add '<line>'         add a rule of the user's own, for this project
#   settings.sh --shared set|remove|add ...    the same, for all projects
#   settings.sh next                 this project's "Next up" list: ideas and open questions, numbered
#   settings.sh next add '<item>'    put one on it
#   settings.sh next remove <n>      take number n off it
#   settings.sh files                where the settings are: the shared file, then this project's
#   settings.sh tidy [--dry-run]     move an older file's rules and "Next up" to where they are now
#
# The project is the repo you run it in (by its main checkout's folder name),
# or the folder itself outside a repo. --project <name> picks one instead.
#
# The files, in ~/.claude/co-herdr:
#   settings.md                      for all projects: settings, and the user's rules
#   projects/<project>.md            the settings of one project, where it differs
#   projects/notes/<project>.md      its rules and its "Next up" list
#   backup/projects/                 each project's file as it was before `tidy` changed it
#
# This is the only place that decides which value is in force: the project's own, else the shared
# one, else the default. Only Merge is never taken from the shared file: a new project, perhaps
# with real users, would then be merged into without anyone having said so.
#
# Until January 2027 all of a project's was in projects/<project>.md. A coordinator from
# before may still write there. So `tidy` runs again before each command that needs the rules or the list.
# shellcheck disable=SC2016  # the $0 and $1 in single quotes are awk's
set -euo pipefail

usage() { sed -n '4,14p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "settings.sh: $*" >&2; exit 1; }

# --- The settings there are ---

keys=(Review Merge PRs Workers Permissions "Worker model" "Compact at" Animations "Message color" Agent)
# What the coordinator asks for, once: the shared ones, and Merge in each project.
asked=(Review PRs Workers)

# about <Key>: what it is without a line of its own, in $default, and what it may be, in $allowed
# and, in words, $values. Fails if there is no such setting.
about() {
  default="" values=""
  case $1 in
    Review) default=skim allowed='none|skim|thorough' ;;
    Merge) default=you allowed='you|me' ;;
    PRs) default=single allowed='single|stacked' ;;
    Workers) default=none allowed='none|[1-9][0-9]*' values="none or a number, 1 or more" ;;
    Permissions) default=auto allowed='auto|manual|acceptEdits' ;;
    "Worker model") allowed='[A-Za-z0-9][^[:space:]]*' values="auto or one model, such as sonnet" ;;
    "Compact at") allowed='[1-9][0-9]{0,8}[kK]?' values="a number of tokens, such as 200k" ;;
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
is_allowed() { local default values allowed; about "$1" && [[ $2 =~ ^($allowed)$ ]]; }

# --- Where they are ---

project="" is_shared=false
while [[ ${1:-} == --* ]]; do
  case $1 in
    --project) project=${2:?}; shift 2 ;;
    --shared) is_shared=true; shift ;;
    *) usage ;;
  esac
done
if [[ -z $project ]]; then
  if common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then
    project=$(basename "$(dirname "$common")")
  else
    project=$(basename "$PWD")
  fi
fi
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
shared="$data/settings.md"
own="$data/projects/$project.md"
notes="$data/projects/notes/$project.md"
backups="$data/backup/projects"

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
  /^#+ / { next_up = ($0 ~ /^## Next up *$/) }
'

# value_in <file> <Key>: what the first line with it says there, or nothing.
value_in() {
  [[ -e $1 ]] || return 0
  KEY=$2 awk "$awk_lib"'
    !next_up && index($0, "- " ENVIRON["KEY"] ":") == 1 { print substr($0, length(ENVIRON["KEY"]) + 4); exit }' "$1" | sed 's/^ *//'
}

# in_force <Key>: its value, in $value, and whose it is, in $from: project, shared, or default.
in_force() {
  local default values allowed
  value=$(value_in "$own" "$1") from=project
  [[ -z $value ]] || return 0
  if [[ $1 != Merge ]]; then
    value=$(value_in "$shared" "$1") from=shared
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
    ENVIRON["SETTINGS"] != "" && !next_up && key($0) != "" { below = 1; next }
    below && /^[ \t]+[^ \t]/ { next }
    { below = 0 }
    next_up || $0 == ENVIRON["SHARED_WORDS"] || $0 == ENVIRON["NOTES_WORDS"] || (NR == 1 && /^# /) { next }
    blank($0) { gap = some; next }
    { if (gap) print ""; gap = 0; some = 1; print }' "$1"
}

# more_in <file>: what it says about a setting besides its value: the lines indented below it, such as
# an exception, and any second line for it.
more_in() {
  [[ -e $1 ]] || return 0
  awk "$awk_lib"'
    { k = next_up ? "" : key($0) }
    k != "" { setting = $0; shown = (seen[k]++ > 0); if (shown) print; next }
    setting != "" && /^[ \t]+[^ \t]/ { if (!shown) print setting; shown = 1; print; next }
    { setting = "" }' "$1"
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
  mkdir -p "$data/state"
  until ln -s "$$" "$path" 2>/dev/null; do
    [[ -w $data/state ]] || die "can't write in $data/state, so nothing was changed"
    owner=$(readlink "$path" || true)
    if [[ -n $owner ]] && ! kill -0 "$owner" 2>/dev/null; then rm -f "$path"; fi
    (( ++tries < 100 )) || die "another session has been changing the settings for 10 seconds, so nothing was changed. If none is: rm $path"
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
  mkdir -p "$(dirname "$to")"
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
    cat "$1" >"$work/before"
    awk "$awk_lib$2" "$work/before" >"$work/after"
    if put "$work/after" "$1" "$work/before"; then return; fi
    (( ++tries < 20 )) || die "$1 keeps changing, so it wasn't written"
  done
}

# start_file <file>: with its title and words, if it isn't there or is empty.
start_file() {
  [[ ! -s $1 ]] || return 0
  case $1 in
    "$shared") printf '# All projects\n\n%s\n\n' "$shared_words" ;;
    "$own") printf '# %s\n\n%s\n\n' "$project" "$own_words" ;;
    "$notes") printf '# %s\n\n%s\n\n' "$project" "$notes_words" ;;
  esac >"$work/start"
  put "$work/start" "$1"
}

# insert <file> <block> [list]: puts the lines of that block after the last line of the settings
# and rules, or of the list "Next up".
insert() {
  start_file "$1"
  BLOCK=$2 LIST=${3:-} rewrite "$1" '
    BEGIN { while ((getline text < ENVIRON["BLOCK"]) > 0) block[++m] = text }
    { line[NR] = $0 }
    /^#+ / { if (start && !end) end = NR; if (next_up && !start) start = NR }
    END {
      n = NR
      if (m && ENVIRON["LIST"] != "" && !start) { if (n && !blank(line[n])) line[++n] = ""; line[++n] = "## Next up"; start = n }
      at = ENVIRON["LIST"] != "" ? (end ? end - 1 : n) : (start ? start - 1 : n)
      if (start) while (at > 0 && blank(line[at])) at--
      for (i = 1; i <= at; i++) print line[i]
      if (m && at && !blank(line[at]) && (line[at] !~ /^- / || block[1] !~ /^- /)) print ""
      for (i = 1; i <= m; i++) print block[i]
      if (m && at < n && !blank(line[at + 1])) print ""
      for (i = at + 1; i <= n; i++) print line[i]
    }'
}

# merge_in <file> <block> [list]: puts in what of that block isn't there yet, each part after the one
# it follows in the block, or else at the end, as `insert` does. So it can be done again when the block has
# changed meanwhile. What is in the block twice is there twice afterwards. A part is a point of a
# list with all below it, a heading, or a paragraph.
merge_in() {
  start_file "$1"
  BLOCK=$2 LIST=${3:-} rewrite "$1" '
    function point(text) { return text ~ /^([-*+]|[0-9]+[.)])[ \t]/ }
    function heading(text) { return text ~ /^#+ / }
    # parts(p, line, listed, n): sorts these lines into part[p, 1] and on, with the blank lines before
    # each in gap and whether it is on "Next up" in on. How many there are is returned, and $last has the blank lines at the end.
    function parts(p, line, listed, n,   i, c, blanks, code) {
      c = 0; blanks = 0; code = 0
      for (i = 1; i <= n; i++) {
        if (code && listed[i] != on[p, c]) code = 0
        if (!code && blank(line[i])) { blanks++; continue }
        if (code || (c && !blanks && listed[i] == on[p, c] && !heading(line[i]) && !point(line[i]) && !heading(part[p, c])))
          part[p, c] = part[p, c] "\n" line[i]
        else { part[p, ++c] = line[i]; gap[p, c] = blanks; on[p, c] = listed[i]; blanks = 0 }
        if (line[i] ~ /^[ \t]*(```|~~~)/) code = !code
      }
      last = blanks
      return c
    }
    function out(text, blanks, is_new) {
      if (printed && (is_new || was_new) && blanks < 1 && !(point(text) && point(before))) blanks = 1
      while (blanks-- > 0) print ""
      print text
      printed = 1; was_new = is_new; before = text
    }
    { line[NR] = $0; listed[NR] = next_up }
    END {
      list = (ENVIRON["LIST"] != "")
      while ((getline text < ENVIRON["BLOCK"]) > 0) { new[++m] = text; new_on[m] = list }
      nb = parts("b", new, new_on, m)
      n = parts("n", line, listed, NR)
      for (b = 1; b <= nb; b++) {
        found = 0
        for (i = at + 1; i <= n && !found; i++) if (!used[i] && on["n", i] == list && part["n", i] == part["b", b]) found = i
        for (i = 1; i <= at && !found; i++) if (!used[i] && on["n", i] == list && part["n", i] == part["b", b]) found = i
        if (found) {
          if (!at) for (i = 1; i < b; i++) first[found, i] = 1  # what comes before the first that is there
          used[found] = 1; at = found
        } else { missing++; if (at) after[at, b] = 1 }
      }
      if (!missing) { for (i = 1; i <= NR; i++) print line[i]; exit }
      if (!at) {
        # None of it is there: at the end of the rules, or of the list.
        for (i = 1; i <= n && !on["n", i]; i++) {}
        if (list && i > n) { part["n", ++n] = "## Next up"; gap["n", n] = (n > 1); on["n", n] = 1; last = 0 }
        if (list) while (i < n && on["n", i + 1]) i++
        else i--
        at = i
        for (b = 1; b <= nb; b++) after[at, b] = 1
        if (at == n) last = 0
      }
      for (i = 0; i <= n; i++) {
        moved = 0
        for (b = 1; b <= nb; b++) if ((i, b) in first) { out(part["b", b], moved ? gap["b", b] : gap["n", i], 1); moved = 1 }
        if (i) out(part["n", i], moved ? 0 : gap["n", i], 0)
        for (b = 1; b <= nb; b++) if ((i, b) in after) out(part["b", b], gap["b", b], 1)
      }
      while (last-- > 0) print ""
    }'
}

# has_more <file> <Key>: whether it says more about that setting than its value: see more_in.
has_more() { more_in "$1" | KEY=$2 awk 'index($0, "- " ENVIRON["KEY"] ":") == 1 { found = 1 } END { exit !found }'; }

# set_line <file> <Key> <value>: in place of the first line for it. What is indented below that stays, and so
# does a second line for it with something below: that would belong to another one otherwise.
set_line() {
  if [[ -e $1 ]] && KEY=$2 awk "$awk_lib"' !next_up && index($0, "- " ENVIRON["KEY"] ":") == 1 { found = 1 } END { exit !found }' "$1"; then
    KEY=$2 LINE="- $2: $3" rewrite "$1" '
      { line[NR] = $0; is_it[NR] = (!next_up && index($0, "- " ENVIRON["KEY"] ":") == 1) }
      END {
        for (i = 1; i <= NR; i++) {
          if (!is_it[i]) print line[i]
          else if (!done++) print ENVIRON["LINE"]
          else if (i < NR && indented(line[i + 1])) print line[i]
        }
      }'
  else
    printf '%s\n' "- $2: $3" >"$work/line"
    insert "$1" "$work/line"
  fi
}

# drop_line <file> <Key>: takes out its lines, with what is indented below them. $work/dropped has them all.
drop_line() {
  : >"$work/dropped"
  [[ -e $1 ]] || return 0
  KEY=$2 DROPPED="$work/dropped" rewrite "$1" '
    BEGIN { printf "" > ENVIRON["DROPPED"] }
    !next_up && index($0, "- " ENVIRON["KEY"] ":") == 1 { gone = 1; print > ENVIRON["DROPPED"]; next }
    gone && indented($0) { print > ENVIRON["DROPPED"]; next }
    { gone = 0; print }'
}

# split_own: sorts $work/old, a copy of this project's file, into $work/own (its settings),
# $work/rules and $work/list. Every line ends up in one of them, except:
#   - the words below the title, which are written anew;
#   - a setting that the shared file says the same of. Never Merge, nor one that is there twice,
#     where the first counts, or that has lines of its own below it.
# Lines that are indented, right below a setting, belong to it.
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
      for (i = 1; i <= NR; i++) if (!in_list[i] && (k = key(line[i])) != "") times[k]++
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
        more = (i < NR && line[i + 1] ~ /^[ \t]+[^ \t]/)
        if (k != "Merge" && times[k] == 1 && !more && (k in says) && says[k] != "" && says[k] == value(line[i])) continue
        print line[i] > own
        while (i < NR && line[i + 1] ~ /^[ \t]+[^ \t]/) print line[++i] > own
      }
    }' "$work/old"
}

# settings_of <file>: how many of its lines are a setting.
settings_of() { awk "$awk_lib"' !next_up && key($0) != "" { n++ } END { print n + 0 }' "$1"; }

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

# back_up: keeps $work/old, never over an earlier one that differs.
back_up() {
  local n=1
  backup="$backups/$project.md"
  while [[ -e $backup ]] && ! cmp -s "$work/old" "$backup"; do n=$((n + 1)); backup="$backups/$project.$n.md"; done
  [[ ! -e $backup ]] || return 0
  mkdir -p "$backups"
  half="$backup.new-$$"
  { cat "$work/old" >"$half" && cmp -s "$work/old" "$half"; } || die "couldn't keep a copy of $own in $backups, so it stays as it is"
  mv -f "$half" "$backup"; half=""
}

# tidy: leaves only settings in this project's file, without those that the shared file says the same
# of. In an order that loses nothing wherever it stops, and that can be done again: first a
# copy, then the notes, and last the file itself, if it's still what was read. Says what it did in $did.
tidy() {
  local dry=${1:-} tries=0 before after backup="" to
  did=""
  [[ -s $own ]] || return 0
  while :; do
    cat "$own" >"$work/old"
    split_own
    before=$(settings_of "$work/old") after=$(settings_of "$work/own")
    [[ -s $work/rules || -s $work/list || $before != "$after" ]] || return 0
    if [[ -n $dry ]]; then did="would tidy up $own, and keep a copy in $backups"; return 0; fi
    if [[ -z $lock ]]; then take_lock; continue; fi  # and look again, now that nobody else writes
    # A file that has to stay as it is keeps its rules too: in both places, they would drift apart.
    to=$(target_of "$own") || exit 1
    [[ -w $to && -w $(dirname "$to") ]] || die "can't write $to, so it stays as it is"
    back_up
    if [[ -s $work/rules ]]; then merge_in "$notes" "$work/rules"; fi
    if [[ -s $work/list ]]; then merge_in "$notes" "$work/list" list; fi
    all_kept || die "something of $own would be lost, so it stays as it is. Please report this"
    if put "$work/own" "$own" "$work/old"; then break; fi
    (( ++tries < 20 )) || die "$own keeps changing, so it wasn't tidied up"
  done
  did="tidied up $own"
  if [[ -s $work/rules || -s $work/list ]]; then did+=": its rules and \"Next up\" are in $notes now"; fi
  if [[ $before != "$after" ]]; then did+="; $((before - after)) of its settings are the same for all projects, and only there now"; fi
  did+=". As it was: $backup"
}

# tidy_to_read: for what only reads. If the file can't be tidied up, as with a read-only one, this says so
# and goes on, with $notes a copy that has its rules and its list too.
tidy_to_read() {
  local view="$work/view"
  tidy dry
  [[ -n $did ]] || return 0
  if "${BASH_SOURCE[0]}" --project "$project" tidy >/dev/null; then return; fi
  echo "settings.sh: $own couldn't be tidied up. All of it still counts" >&2
  if [[ -s $notes ]]; then cat "$notes" >"$view"; else printf '# %s\n\n' "$project" >"$view"; fi
  if [[ -s $work/rules ]]; then merge_in "$view" "$work/rules"; fi
  if [[ -s $work/list ]]; then merge_in "$view" "$work/list" list; fi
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
  echo "| $1 | ${value:-not set}$note | $where | ${default:-not set} |"
}

show() {
  local k value from rules missing=() files=("$shared" "$own" "$data/projects/notes/$project.md")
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
  for k in "${asked[@]}"; do in_force "$k"; [[ $from != default ]] || missing+=("$k"); done
  in_force Merge
  if [[ ${#missing[@]} -gt 0 || $from == default ]]; then
    printf '\nNot set yet, so ask the user first, in one question:\n'
    [[ ${#missing[@]} -eq 0 ]] || echo "- for all projects (settings.sh --shared set): ${missing[*]/%/,}" | sed 's/,$//'
    [[ $from != default ]] || echo "- for this project alone (settings.sh set): Merge"
  fi
  printf '\nFiles:\n'
  for k in "${files[@]}"; do [[ ! -e $k ]] || echo "- $k"; done
}

# one_line <text>: a line break in it would start a line of its own, perhaps a setting.
one_line() { printf '%s' "$1" | tr '\r\n' '  '; }

# --- The commands ---

if $is_shared; then case ${1:-} in get|set|add|remove|path) ;; *) usage ;; esac; fi

case ${1:-} in
  path) if $is_shared; then echo "$shared"; else echo "$own"; fi ;;
  files) printf '%s\n' "$shared" "$own" ;;
  tidy)
    [[ $# -eq 1 || ( $# -eq 2 && $2 == --dry-run ) ]] || usage
    tidy "${2:+dry}"
    [[ -z $did ]] || echo "$did" ;;
  show)
    tidy_to_read
    show ;;
  get)
    [[ $# -eq 2 ]] || usage
    if $is_shared; then value_in "$shared" "$2"
    elif is_setting "$2"; then in_force "$2"; printf '%s\n' "$value"
    else tidy_to_read; value_in "$notes" "$2"; fi ;;
  set)
    [[ $# -eq 3 && $2 =~ ^[A-Za-z][A-Za-z0-9\ -]*$ ]] || usage
    new=$(one_line "$3")
    if is_setting "$2"; then
      about "$2"
      is_allowed "$2" "$new" || die "$2 can be $values, not: $new"
      if $is_shared; then
        [[ $2 != Merge ]] || die "who merges is set in each project, never for all at once: leave out --shared"
        take_lock
        set_line "$shared" "$2" "$new"
        echo "set for all projects: - $2: $new"
        differs=$(value_in "$own" "$2")
        [[ -z $differs || $differs == "$new" ]] || echo "but $project has its own, which counts there: - $2: $differs. To follow the shared one: settings.sh remove '$2'"
      else
        take_lock
        if [[ $2 != Merge && $(value_in "$shared" "$2") == "$new" ]] && ! has_more "$own" "$2"; then
          drop_line "$own" "$2"
          echo "set: - $2: $new, as for all projects. So $project has no line of its own, and follows the shared one from now on"
        else
          set_line "$own" "$2" "$new"
          echo "set for $project: - $2: $new"
        fi
      fi
    else
      # A rule with a name, such as Setup.
      if $is_shared; then to=$shared; else tidy; to=$notes; fi
      take_lock
      set_line "$to" "$2" "$new"
      echo "set: - $2: $new"
    fi ;;
  add)
    [[ $# -eq 2 && -n $2 ]] || usage
    line=$(one_line "$2")
    # A setting, said as a rule.
    name=${line%%:*} said=${line#*:}
    said=${said#"${said%%[! ]*}"}
    if [[ $line == *:* ]] && is_setting "$name"; then
      if is_allowed "$name" "$said"; then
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
    if $is_shared; then to=$shared
    elif is_setting "$2"; then to=$own
    else tidy; to=$notes; fi
    take_lock
    drop_line "$to" "$2"
    if is_setting "$2"; then in_force "$2"; echo "removed: $2. In force in $project now: ${value:-not set} ($from)"
    else echo "removed: $2"; fi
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
          next_up && /^- / && ++n == ENVIRON["ITEM"] + 0 { gone = 1; next }
          gone && indented($0) { next }  # it belongs to that one
          { gone = 0; print }'
        echo "removed: $gone" ;;
      *) usage ;;
    esac ;;
  *) usage ;;
esac
