#!/usr/bin/env bash
# Link herdr-coord into place, so a `git pull` here updates every machine:
#   bin/coordinator        -> ~/.local/bin/coordinator
#   roles/coordinator.md   -> ~/.claude/coordinator/prompt.md
#   skills/<name>/         -> ~/.claude/skills/<name>
# A file already there that isn't this link is kept as <name>.before-herdr-coord
# (with the time added if that name is taken too).
#
#   ./install.sh [--dry-run]
set -euo pipefail

dry=false
[[ ${1:-} == --dry-run ]] && dry=true
here=$(cd "$(dirname "$0")" && pwd)

link() {
  local from=$1 to=$2
  if [[ -L $to && $(readlink "$to") == "$from" ]]; then echo "ok       $to"; return; fi
  if $dry; then
    [[ -e $to || -L $to ]] && echo "would keep $to as $to.before-herdr-coord"
    echo "would link $to -> $from"; return
  fi
  mkdir -p "$(dirname "$to")"
  if [[ -e $to || -L $to ]]; then
    local keep="$to.before-herdr-coord"
    [[ -e $keep || -L $keep ]] && keep="$keep.$(date +%Y%m%d-%H%M%S)"  # never overwrite an earlier one
    mv "$to" "$keep"
    echo "kept     $keep"
  fi
  ln -s "$from" "$to"
  echo "linked   $to -> $from"
}

link "$here/bin/coordinator" "$HOME/.local/bin/coordinator"
link "$here/roles/coordinator.md" "$HOME/.claude/coordinator/prompt.md"
for skill in "$here"/skills/*/; do
  skill=${skill%/}
  link "$skill" "$HOME/.claude/skills/$(basename "$skill")"
done
$dry || mkdir -p "$HOME/.claude/coordinator/projects"

for tool in herdr claude git gh jq; do
  command -v "$tool" >/dev/null || echo "missing  $tool: the coordinator and its skills need it"
done
settings="$HOME/.claude/settings.json"
if [[ -r $settings ]] && [[ $(jq -r '.remoteControlAtStartup // false' "$settings" 2>/dev/null) == true ]]; then
  echo "note     remoteControlAtStartup is true in $settings: workers would get Remote Control too. Set it to false"
fi
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "note     ~/.local/bin isn't on your PATH" ;; esac
