#!/usr/bin/env bash
# Link Heel into place, so a new version checked out here (`heel update`) is in use at once:
#   bin/heel               -> ~/.local/bin/heel
#   roles/coordinator.md   -> ~/.config/heel/coordinator.md (the role)
#   dashboard/             -> ~/.config/heel/dashboard (the panes beside a coordinator)
#   skills/<name>/         -> ~/.claude/skills/<name>
# and installs herdr's own skill, if it's missing, from `herdr --skill`, gets the panes' program
# for this machine (dashboard/fetch.sh), and brings the lines that `heel sidebar --write` put in herdr's
# config up to date (dashboard/sidebar.sh).
# The links of commands, skills and themes that are gone here are taken away.
# An install from before 0.4.0, when Heel had another name, is brought to 0.4.0 first, which moves its settings.
# A file already there that isn't this link is kept as <name>.before-heel
# (with the time added if that name is taken too).
#
# The first install on a machine moves a fresh clone from main to the latest release. --main keeps
# it on main, for work on Heel itself. An install that is there already stays on what it follows,
# and so does a clone that was ever installed from, as it may be in use from another home folder.
#
#   ./install.sh [--dry-run] [--main]
set -euo pipefail

dry=false main=false
for arg in "$@"; do
  case $arg in
    --dry-run) dry=true ;;
    --main) main=true ;;
    *) echo "usage: ./install.sh [--dry-run] [--main]" >&2; exit 2 ;;
  esac
done
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=bin/version.sh
source "$here/bin/version.sh"
# shellcheck source=bin/installed.sh
source "$here/bin/installed.sh"

# to_latest: this clone at the latest release, and that one's install.sh instead of this one. Not
# with work of one's own in it.
to_latest() {
  local tag
  if has_changes "$here" || [[ $(git -C "$here" rev-list --count origin/main..HEAD 2>/dev/null) != 0 ]]; then
    echo "note     this clone has work of your own, so it stays on main"; return
  fi
  if ! tag=$(latest_release); then
    echo "note     couldn't ask GitHub for the latest release, so this clone stays on main. Later: heel update --release"; return
  fi
  if [[ -z $tag ]]; then echo "note     there is no release yet, so this clone stays on main. Later: heel update --release"; return; fi
  if $dry; then echo "would check out $tag, the latest release (--main: stay on main)"; return; fi
  if ! to_release "$here" "$tag"; then echo "note     couldn't check out $tag, so this clone stays on main. Later: heel update --release"; return; fi
  echo "version  $tag, the latest release (to stay on main instead: heel update --main)"
  exec "$here/install.sh"
}
# from_before: whether an install from before 0.4.0 is in use, by its link to the role: that was in a folder in ~/.claude. A main
# from shortly before 0.4.0 had it in $data already, but only the old command. Another program can be called coh too.
from_before() {
  local role to bin="$HOME/.local/bin"
  to=$(readlink "$bin/coh" || true)
  if [[ ! -L $bin/heel && $to == */bin/coh ]] && [[ ! -e $to || -e ${to%/bin/coh}/roles/coordinator.md ]]; then return 0; fi
  [[ ! -L $data/coordinator.md ]] || return 1
  for role in "$HOME"/.claude/*/coordinator.md; do
    if [[ -L $role && $(readlink "$role") == */roles/coordinator.md ]]; then return 0; fi
  done
  return 1
}
# to_0_4_0: only that version knows the old name and the old places. Its own install.sh goes on.
to_0_4_0() {
  local latest="heel update"
  if ! is_clone "$here"; then
    echo "missing  0.4.0: only that one can bring over an install from before it, and $here is no clone that could go there. Get Heel with git clone, and run install.sh in that one" >&2
    exit 1
  fi
  [[ $(branch_of "$here") != main ]] || latest+=" --main"
  if $dry; then echo "would check out v0.4.0 first: only that one can bring over an install from before it. Then, for the latest: $latest"; exit 0; fi
  if has_changes "$here" || ! to_release "$here" v0.4.0; then
    echo "missing  0.4.0: only that one can bring over an install from before it, so run: git -C $here checkout v0.4.0 && $here/install.sh && $latest" >&2
    exit 1
  fi
  echo "version  v0.4.0 for now, as only that one can bring over an install from before it. For the latest: end the coordinators and general sessions that are open with /exit once their leads are done, bring them back with heel resume, then run: $latest"
  exec "$here/install.sh"
}
if from_before; then to_0_4_0; fi
first=true
for old in "$HOME/.local/bin/heel" "$data"; do
  [[ ! -e $old && ! -L $old ]] || first=false
done
# Every install leaves this folder in its clone: git ignores it, and the panes' program goes there.
used="$here/dashboard/bin"
if $first && ! $main && is_clone "$here" && [[ $(branch_of "$here") == main ]]; then
  if [[ ! -e $used ]]; then to_latest
  else echo "note     this clone was installed from before, so it stays on main. For the releases: heel update --release"; fi
fi
$dry || mkdir -p "$used" 2>/dev/null || true  # a clone this user can't write to can't be moved either

link() {
  local from=$1 to=$2
  # -ef: the same place by another path, as when the clone is reached through a link.
  if [[ -L $to && ( $(readlink "$to") == "$from" || $to -ef $from ) ]]; then echo "ok       $to"; return; fi
  # This clone's folder was renamed or moved: the link is ours, and leads nowhere now.
  if [[ -L $to && ! -e $to && $(readlink "$to") == *"${from#"$here"}" ]]; then
    if $dry; then echo "would link $to -> $from, instead of $(readlink "$to"), which is gone"; return; fi
    rm "$to"
  fi
  if $dry; then
    [[ -e $to || -L $to ]] && echo "would keep $to as $to.before-heel"
    echo "would link $to -> $from"; return
  fi
  mkdir -p "$(dirname "$to")"
  if [[ -e $to || -L $to ]]; then
    local keep="$to.before-heel"
    [[ -e $keep || -L $keep ]] && keep="$keep.$(date +%Y%m%d-%H%M%S)"  # never overwrite an earlier one
    mv "$to" "$keep"
    echo "kept     $keep"
  fi
  ln -s "$from" "$to"
  echo "linked   $to -> $from"
}

# Where the clone was at the last install, by the role's link: it may have been moved since.
was=$(readlink "$data/coordinator.md" || true)
was=${was%/roles/coordinator.md}

# The folder with the settings, and in it state/, for what is only this machine's: locks, logs and numbers.
if [[ -L $data && ! -e $data ]]; then
  echo "missing  $data is a link to $(readlink "$data"), and that isn't there. Bring it back, or remove the link to start without it, and run install.sh again" >&2
  exit 1
fi
if ! $dry; then
  keep_in "$data" && keep_in "$new_state" || exit 1
  mkdir -p "$data"
  # From another machine, as with a repo that has all of ~/.config: it's this one's only.
  if [[ -L $data/state && ! -e $data/state ]]; then rm "$data/state"; fi
  if [[ ! -e $data/state && ! -L $data/state ]]; then
    # Not into itself, by an XDG_STATE_HOME that is the same as XDG_CONFIG_HOME.
    if [[ $new_state/ == "$data"/* ]]; then mkdir "$data/state"; else mkdir -p "$new_state" && ln -s "$new_state" "$data/state"; fi
  fi
  if [[ ! -e $home_data && ! -L $home_data ]]; then mkdir -p "$(dirname "$home_data")" && ln -s "$data" "$home_data"; fi
elif [[ ! -e $data ]]; then echo "would make $data, for your settings, and $new_state, for what scripts remember"; fi
if [[ ! -L $data/projects && -L $data/projects/projects ]]; then echo "note     your link $data/projects/projects is inside of projects/, where it doesn't count. It belongs in the place of that folder"; fi

link "$here/bin/heel" "$HOME/.local/bin/heel"
link "$here/roles/coordinator.md" "$data/coordinator.md"
link "$here/dashboard" "$data/dashboard"
# is_gone_theme <file>: whether it's our link to one of the fixed colors that Message color had. An open session may need it: see below.
is_gone_theme() {
  local name to
  name=$(basename "$1" .json)
  case ${name%-light} in heel-blue|heel-teal|heel-purple|heel-amber) ;; *) return 1 ;; esac
  to=$(readlink "$1") || return 1
  [[ $to == heel-theme.json ]] || { [[ $to == */themes/"$name.json" ]] && [[ ! -e $1 || -e ${to%/themes/*}/roles/coordinator.md ]]; }
}
# One that was renamed or removed here leaves its old link behind: take away those into this repo. Any other link, file or folder of
# such a name is the user's.
took=false
for old in "$HOME"/.local/bin/* "$HOME"/.claude/{skills,themes}/*; do
  if [[ ! -L $old || -e $old ]] || is_gone_theme "$old"; then continue; fi
  to=$(readlink "$old") what=$(basename "$(dirname "$old")")
  [[ $to == "$here/$what"/* || ( -n $was && $to == "$was/$what"/* && ! -e $here/$what/$(basename "$to") ) ]] || continue
  if $dry; then echo "would remove $old, as it's gone from Heel"
  else rm "$old"; echo "removed  $old, as it's gone from Heel"; took=true; fi
  for kept in "$old".before-*; do [[ ! -e $kept ]] || echo "note     $kept is yours, moved out of the way by an earlier install: you can give it its name back"; done
done
! $took || echo "note     a session that has been open since before may still go by what was removed. Once its work is done, end it with /exit and bring it back with heel resume"
for skill in "$here"/skills/*/; do
  skill=${skill%/}
  link "$skill" "$HOME/.claude/skills/$(basename "$skill")"
done
# projects/ is made with the first setting in it: a script of the user's that links a folder of theirs there
# would make the link inside one that is there already.
# Project settings used to live in ~/.claude/coordinator/projects: move them over.
for old in "$HOME"/.claude/coordinator/projects/*.md; do
  [[ -e $old ]] || continue
  new="$data/projects/$(basename "$old")"
  if [[ -e $new ]]; then echo "note     both $old and $new exist: merge them by hand"
  elif $dry; then echo "would move $old to $new"
  else mkdir -p "$data/projects"; mv "$old" "$new" && echo "moved    $old to $new"; fi
done

# The program that reads the settings and draws the panes, ready-made for this machine. Without it the rest is installed all
# the same, but no coordinator, lead or worker starts, and nothing is merged: nobody can tell what is set.
if $dry; then "$here/dashboard/fetch.sh" --dry-run; else "$here/dashboard/fetch.sh" || true; fi
# shellcheck source=dashboard/settings-program.sh
source "$here/dashboard/settings-program.sh"

# Until January 2027 Message color had eight fixed colors too, each a theme that was linked from here. What names one gets
# `theme` now. A session, or the user's own settings, can still have one: without its file, Claude Code forgets the
# color of the messages. So until the first install without such a session, that one leads to the theme that is left.
# themes_in_use: what names a theme in the user's own settings, the open sessions, and those that herdr starts again, as
# custom:<name>. Fails if it can't tell.
themes_in_use() {
  local open file kept again files=("$HOME/.claude/settings.json" "$HOME/.claude.json")
  open=$(ps -axww -o command= 2>/dev/null) && [[ -n $open ]] || return 1
  # A lead or a worker has it in the file that it was started with. By bytes, as a Mac's sed stops at one that is no text, in
  # the command of any program.
  while IFS= read -r file; do
    [[ -r $file ]] || return 1
    files+=("$file")
  done < <(LC_ALL=C sed -n 's|.* --settings \(/.*\.settings\.json\).*|\1|p' <<<"$open")
  # herdr keeps the command of each, and starts it again with the same file, as after a restart of the Mac. Until then
  # nothing of it runs. One whose file is gone with its worktree has no color to lose.
  for kept in "${XDG_CONFIG_HOME:-$HOME/.config}"/herdr/{,sessions/*/}session.json; do
    [[ -e $kept ]] || continue
    again=$(jq -r '.. | strings | select(test("^/.*\\.settings\\.json$"))' "$kept" 2>/dev/null) || return 1
    files+=("$kept")
    while IFS= read -r file; do
      [[ -r $file || ! -e $file ]] || return 1
      files+=("$file")
    done <<<"$again"
  done
  { printf '%s\n' "$open"; cat "${files[@]}" 2>/dev/null || true; } | LC_ALL=C grep -aoE 'custom:[a-z-]+' || true
}
gone=() removed=()
for theme in "$HOME"/.claude/themes/*.json; do ! is_gone_theme "$theme" || gone+=("$theme"); done
if [[ ${#gone[@]} -gt 0 ]]; then
  in_use=$(themes_in_use) || in_use=unknown
  for theme in "${gone[@]}"; do
    if [[ $in_use != unknown && $'\n'$in_use$'\n' != *$'\n'"custom:$(basename "$theme" .json)"$'\n'* ]]; then removed+=("$theme")
    elif [[ -L $theme && $(readlink "$theme") != heel-theme.json ]]; then
      if $dry; then echo "would link $theme -> heel-theme.json, as a session still uses it"; continue; fi
      # shellcheck source=dashboard/binary.sh
      ( source "$here/dashboard/binary.sh" && [[ -x $program ]] && "$program" theme claude ) || true
      rm "$theme"; ln -s heel-theme.json "$theme"
      echo "linked   $theme -> heel-theme.json, as a session still uses it"
    fi
  done
fi
if [[ ${#removed[@]} -gt 0 ]]; then
  if $dry; then echo "would remove Heel's themes in $HOME/.claude/themes that nothing uses any more"
  else rm -f "${removed[@]}"; echo "removed  Heel's themes in $HOME/.claude/themes that nothing uses any more"; fi
fi

# Older settings: Worker model was for leads too, a project's file has only its settings now, not its rules and "Next up",
# and Message color has no fixed colors.
settings_sh="$here/skills/heel-settings/settings.sh"
ready=true
if ! settings_ready; then
  ready=false
  $dry || echo "missing  the program, so your settings can't be read, and nothing starts until it's there: see above"
elif $dry; then "$settings_sh" carry --dry-run
else "$settings_sh" carry || echo "note     your settings stay as they are for now, and work all the same"; fi
for file in "$data"/projects/*.md; do
  $ready && [[ -e $file ]] || continue
  if $dry; then "$settings_sh" --project "$(basename "$file" .md)" tidy --dry-run
  else "$settings_sh" --project "$(basename "$file" .md)" tidy || echo "note     $file stays as it is for now, and works all the same"; fi
done

# herdr's config, only if the lines of an earlier Heel are in it: `heel sidebar` adds them.
if $dry; then "$here/dashboard/sidebar.sh" --update --dry-run || true; else "$here/dashboard/sidebar.sh" --update || true; fi

# The coordinator and its skills lean on herdr's own skill for the herdr CLI.
# herdr prints the copy that matches its version.
herdr_skill="$HOME/.claude/skills/herdr/SKILL.md"
if [[ ! -s $herdr_skill ]]; then
  if ! command -v herdr >/dev/null; then
    echo "missing  herdr, so its skill too: install herdr (https://herdr.dev/tui/), then run install.sh again in a terminal"
  elif $dry; then
    echo "would install herdr's skill at $herdr_skill, from herdr --skill"
  else
    mkdir -p "$(dirname "$herdr_skill")"
    if herdr --skill >"$herdr_skill.new" 2>/dev/null && [[ -s $herdr_skill.new ]]; then
      mv "$herdr_skill.new" "$herdr_skill"; echo "installed herdr's skill at $herdr_skill"
    else
      rm -f "$herdr_skill.new"
      echo "missing  herdr's skill: this herdr can't print it, so it may be too old. Update herdr, then run install.sh again"
    fi
  fi
else
  echo "ok       $herdr_skill"
fi

for tool in herdr claude git gh jq; do
  command -v "$tool" >/dev/null || echo "missing  $tool: the coordinator and its skills need it"
done
# Not grep -q: it stops reading at the match, and gh then fails on the closed pipe.
if command -v gh >/dev/null && ! gh extension list 2>/dev/null | grep "github/gh-stack" >/dev/null; then
  echo "optional gh stack isn't installed: stacked pull requests then stay a plain chain. To install it, in a terminal: gh extension install github/gh-stack"
fi
if command -v gh >/dev/null && ! gh auth status >/dev/null 2>&1; then
  echo "note     gh isn't logged in: run gh auth login in a terminal, as pull requests and CI go through it"
fi
if command -v herdr >/dev/null && herdr integration status 2>/dev/null | grep '^claude: not installed' >/dev/null; then
  echo "note     herdr's integration for Claude Code isn't installed, so the report can't show what a lead asks you: run herdr integration install claude in a terminal"
fi
settings="$HOME/.claude/settings.json"
if [[ -r $settings ]] && [[ $(jq -r '.remoteControlAtStartup // false' "$settings" 2>/dev/null) == true ]]; then
  echo "note     remoteControlAtStartup is true in $settings: leads and workers would get Remote Control too. Set it to false"
fi
case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo "note     ~/.local/bin isn't on your PATH" ;; esac
echo "ok       $(version_of "$here")"
