#!/usr/bin/env bash
# Show and change a project's coordinator settings, kept in
# ~/.claude/co-herdr/projects/<project>.md: one line per setting.
#
#   settings.sh path                 where the file is
#   settings.sh show                 the file, or that there is none yet
#   settings.sh get <Key>            a setting's value, or nothing
#   settings.sh set <Key> <value>    set "- Key: value", replacing the old line
#   settings.sh add '<line>'         add a line of the user's own, as "- <line>"
#   settings.sh remove <Key>         take a setting out
#   settings.sh next                 the "Next up" list: ideas and open questions, numbered
#   settings.sh next add '<item>'    put one on it
#   settings.sh next remove <n>      take number n off it
#
# The project is the repo you run it in (by its main checkout's folder name),
# or the folder itself outside a repo. --project <name> picks one instead.
# shellcheck disable=SC2016  # the $0 and $next_up in single quotes are awk's
set -euo pipefail

usage() { sed -n '5,13p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }

project=""
if [[ ${1:-} == --project ]]; then project=${2:?}; shift 2; fi
if [[ -z $project ]]; then
  if common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then
    project=$(basename "$(dirname "$common")")
  else
    project=$(basename "$PWD")
  fi
fi
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
file="$data/projects/$project.md"

create() {
  [[ -e $file ]] && return
  mkdir -p "$(dirname "$file")"
  printf '# %s\n\nWhat the coordinator follows in this project. Tell it to change something, or edit this file.\n\n' "$project" >"$file"
}

# The settings are the lines outside "## Next up", which is a list of its own at the
# end: an idea there may look like a setting. awk skips it with this, as $next_up.
next_up='/^#+ / { next_up = ($0 ~ /^## Next up *$/) }'

# rewrite <awk program>: the file, changed by it. Written in place, as the file may be a link.
rewrite() {
  local tmp
  tmp=$(mktemp)
  awk "$1" "$file" >"$tmp"
  cat "$tmp" >"$file"
  rm -f "$tmp"
}

# insert: puts $LINE after the last line of the settings, or of the list with $LIST set.
insert() {
  rewrite '
    { line[NR] = $0 }
    /^#+ / { if (start && !end) end = NR; if ($0 ~ /^## Next up *$/ && !start) start = NR }
    END {
      if (ENVIRON["LIST"] != "" && !start) { if (line[NR] !~ /^[ \t]*$/) line[++NR] = ""; line[++NR] = "## Next up"; start = NR }
      at = ENVIRON["LIST"] != "" ? (end ? end - 1 : NR) : (start ? start - 1 : NR)
      if (start) while (at > 0 && line[at] ~ /^[ \t]*$/) at--
      for (i = 1; i <= at; i++) print line[i]
      if (start && at && line[at] !~ /^- /) print ""
      print ENVIRON["LINE"]
      for (i = at + 1; i <= NR; i++) print line[i]
    }'
}

case ${1:-} in
  path) echo "$file" ;;
  show) if [[ -e $file ]]; then cat "$file"; else echo "no settings yet for $project ($file)"; fi ;;
  get)
    [[ $# -eq 2 ]] || usage
    [[ -e $file ]] && KEY=$2 awk "$next_up"' BEGIN { key = ENVIRON["KEY"] } !next_up && index($0, "- " key ":") == 1 { v = substr($0, length(key) + 4); sub(/^ +/, "", v); print v; exit }' "$file"
    true ;;
  set)
    [[ $# -eq 3 && $2 =~ ^[A-Za-z][A-Za-z0-9\ -]*$ ]] || usage
    create
    if KEY=$2 awk "$next_up"' !next_up && index($0, "- " ENVIRON["KEY"] ":") == 1 { found = 1 } END { exit !found }' "$file"; then
      KEY=$2 LINE="- $2: $3" rewrite "$next_up"'
        !next_up && index($0, "- " ENVIRON["KEY"] ":") == 1 { if (!done) print ENVIRON["LINE"]; done = 1; next }
        { print }'
    else
      LINE="- $2: $3" insert
    fi
    echo "set: - $2: $3" ;;
  add)
    [[ $# -eq 2 ]] || usage
    create
    LINE="- $2" insert
    echo "added: - $2" ;;
  remove)
    [[ $# -eq 2 && -e $file ]] || usage
    KEY=$2 rewrite "$next_up"' next_up || index($0, "- " ENVIRON["KEY"] ":") != 1'
    echo "removed: $2" ;;
  next)
    items=""
    [[ ! -e $file ]] || items=$(awk "$next_up"' next_up && /^- / { print ++n ". " substr($0, 3) }' "$file")
    case ${2:-} in
      "") [[ $# -eq 1 ]] || usage
        echo "${items:-nothing next up}" ;;
      add) [[ $# -eq 3 && -n $3 ]] || usage
        create
        item=$(printf '%s' "$3" | tr '\n' ' ')
        LIST=1 LINE="- $item" insert
        echo "next up: $item" ;;
      remove) [[ $# -eq 3 && $3 =~ ^[1-9][0-9]*$ ]] || usage
        gone=$(awk -v n="$3" 'index($0, n ". ") == 1' <<<"$items")
        [[ -n $gone ]] || { echo "settings.sh: no item $3 next up" >&2; exit 1; }
        ITEM=$3 rewrite "$next_up"' next_up && /^- / && ++n == ENVIRON["ITEM"] + 0 { next } { print }'
        echo "removed: $gone" ;;
      *) usage ;;
    esac ;;
  *) usage ;;
esac
