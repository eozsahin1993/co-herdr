#!/usr/bin/env bash
# Show and change a project's coordinator settings, kept in
# ~/.claude/herdr-coord/projects/<project>.md: one line per setting.
#
#   settings.sh path                 where the file is
#   settings.sh show                 the file, or that there is none yet
#   settings.sh get <Key>            a setting's value, or nothing
#   settings.sh set <Key> <value>    set "- Key: value", replacing the old line
#   settings.sh add '<line>'         add a line of the user's own, as "- <line>"
#   settings.sh remove <Key>         take a setting out
#
# The project is the repo you run it in (by its main checkout's folder name),
# or the folder itself outside a repo. --project <name> picks one instead.
set -euo pipefail

usage() { sed -n '5,10p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }

project=""
if [[ ${1:-} == --project ]]; then project=${2:?}; shift 2; fi
if [[ -z $project ]]; then
  if common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then
    project=$(basename "$(dirname "$common")")
  else
    project=$(basename "$PWD")
  fi
fi
file="$HOME/.claude/herdr-coord/projects/$project.md"

create() {
  [[ -e $file ]] && return
  mkdir -p "$(dirname "$file")"
  printf '# %s\n\nWhat the coordinator follows in this project. Tell it to change something, or edit this file.\n\n' "$project" >"$file"
}

case ${1:-} in
  path) echo "$file" ;;
  show) if [[ -e $file ]]; then cat "$file"; else echo "no settings yet for $project ($file)"; fi ;;
  get)
    [[ $# -eq 2 ]] || usage
    [[ -e $file ]] && KEY=$2 awk 'BEGIN { key = ENVIRON["KEY"] } index($0, "- " key ":") == 1 { v = substr($0, length(key) + 4); sub(/^ +/, "", v); print v; exit }' "$file"
    true ;;
  set)
    [[ $# -eq 3 && $2 =~ ^[A-Za-z][A-Za-z0-9\ -]*$ ]] || usage
    create
    tmp=$(mktemp)
    KEY=$2 LINE="- $2: $3" awk '
      BEGIN { key = ENVIRON["KEY"]; line = ENVIRON["LINE"] }
      index($0, "- " key ":") == 1 { if (!done) print line; done = 1; next }
      { print }
      END { if (!done) print line }' "$file" >"$tmp"
    mv "$tmp" "$file"
    echo "set: - $2: $3" ;;
  add)
    [[ $# -eq 2 ]] || usage
    create
    printf -- '- %s\n' "$2" >>"$file"
    echo "added: - $2" ;;
  remove)
    [[ $# -eq 2 && -e $file ]] || usage
    tmp=$(mktemp)
    KEY=$2 awk 'BEGIN { key = ENVIRON["KEY"] } index($0, "- " key ":") != 1' "$file" >"$tmp"
    mv "$tmp" "$file"
    echo "removed: $2" ;;
  *) usage ;;
esac
