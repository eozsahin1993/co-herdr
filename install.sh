#!/usr/bin/env bash
# Link herdr-coord into place, so a `git pull` here updates every machine:
#   bin/coordinator        -> ~/.local/bin/coordinator
#   roles/coordinator.md   -> ~/.claude/herdr-coord/coordinator.md (the role)
#   dashboard/             -> ~/.claude/herdr-coord/dashboard (the panes beside a coordinator)
#   skills/<name>/         -> ~/.claude/skills/<name>
# and installs herdr's own skill, if it's missing, from `herdr --skill`.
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
link "$here/roles/coordinator.md" "$HOME/.claude/herdr-coord/coordinator.md"
link "$here/dashboard" "$HOME/.claude/herdr-coord/dashboard"
# A skill renamed or removed here leaves its old link behind: take away those into this repo.
for old in "$HOME"/.claude/skills/*; do
  [[ -L $old && ! -e $old && $(readlink "$old") == "$here"/skills/* ]] || continue
  if $dry; then echo "would remove $old, as its skill is gone"
  else rm "$old"; echo "removed  $old, as its skill is gone"; fi
done
for skill in "$here"/skills/*/; do
  skill=${skill%/}
  link "$skill" "$HOME/.claude/skills/$(basename "$skill")"
done
$dry || mkdir -p "$HOME/.claude/herdr-coord/projects"
# Project settings used to live in ~/.claude/coordinator/projects: move them over.
for old in "$HOME"/.claude/coordinator/projects/*.md; do
  [[ -e $old ]] || continue
  new="$HOME/.claude/herdr-coord/projects/$(basename "$old")"
  if [[ -e $new ]]; then echo "note     both $old and $new exist: merge them by hand"
  elif $dry; then echo "would move $old to $new"
  else mv "$old" "$new" && echo "moved    $old to $new"; fi
done

# The coordinator and its skills lean on herdr's own skill for the herdr CLI.
# herdr prints the copy that matches its version.
herdr_skill="$HOME/.claude/skills/herdr/SKILL.md"
if [[ ! -e $herdr_skill ]]; then
  if ! command -v herdr >/dev/null; then
    echo "missing  herdr, so its skill too: install herdr (https://herdr.dev), then run install.sh again in a terminal"
  elif $dry; then
    echo "would install herdr's skill at $herdr_skill, from herdr --skill"
  else
    mkdir -p "$(dirname "$herdr_skill")"
    herdr --skill >"$herdr_skill" && echo "installed herdr's skill at $herdr_skill"
  fi
else
  echo "ok       $herdr_skill"
fi

for tool in herdr claude git gh jq; do
  command -v "$tool" >/dev/null || echo "missing  $tool: the coordinator and its skills need it"
done
command -v python3 >/dev/null || echo "missing  python3: the report and usage panes beside a coordinator, and the order in herdr's sidebar, need it"
# Not grep -q: it stops reading at the match, and gh then fails on the closed pipe.
if command -v gh >/dev/null && ! gh extension list 2>/dev/null | grep "github/gh-stack" >/dev/null; then
  echo "optional gh stack isn't installed: stacked pull requests then stay a plain chain. To install it, in a terminal: gh extension install github/gh-stack"
fi
if command -v gh >/dev/null && ! gh auth status >/dev/null 2>&1; then
  echo "note     gh isn't logged in: run gh auth login in a terminal, as pull requests and CI go through it"
fi
settings="$HOME/.claude/settings.json"
if [[ -r $settings ]] && [[ $(jq -r '.remoteControlAtStartup // false' "$settings" 2>/dev/null) == true ]]; then
  echo "note     remoteControlAtStartup is true in $settings: leads and workers would get Remote Control too. Set it to false"
fi
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "note     ~/.local/bin isn't on your PATH" ;; esac
