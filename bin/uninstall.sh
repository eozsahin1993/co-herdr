# shellcheck shell=bash disable=SC2154  # some variables are bin/coh's
# Sourced by bin/coh for `coh uninstall`: takes away what install.sh and get.sh put in place for co-herdr
# itself, after a yes. Never the user's: their settings, rules and lists stay, and so do their projects with all
# branches and worktrees, a clone of co-herdr that they made themselves or worked in, and the tools, which other
# things may use.
# shellcheck source=bin/key.sh
source "$(dirname "$self")/key.sh"
# shellcheck source=bin/version.sh
source "$(dirname "$self")/version.sh"

# is_only_ours <clone>: whether it's the one that get.sh made, with nothing in it that isn't on GitHub. Whatever git can't
# say counts as the user's.
is_only_ours() {
  local files marked commits trees published=(--remotes)
  [[ -d $HOME/.local/share/co-herdr && ! -L $HOME/.local/share/co-herdr && $1 -ef $HOME/.local/share/co-herdr ]] || return 1
  is_clone "$1" || return 1
  # Ignored files too, as they can be notes and settings. Only what we build there is ours.
  files=$(git -C "$1" status --porcelain --ignored --untracked-files=normal | sed -E '/^!! dashboard\/(bin|target)\/$/d') || return 1
  # Files whose changes git was told not to show.
  marked=$(git -C "$1" ls-files -v | sed '/^H /d') || return 1
  [[ -z $files$marked ]] || return 1
  trees=$(git -C "$1" worktree list --porcelain) || return 1
  [[ $(grep -c '^worktree ' <<<"$trees") == 1 ]] || return 1
  # Any commit it has: of a branch, a tag, a stash, or one that nothing leads to anymore. The release that is
  # checked out came from GitHub, and those before it are part of it.
  [[ -z $(version_tag "$1") ]] || published+=(HEAD)
  commits=$(git -C "$1" log --format=%h --all --reflog --not "${published[@]}") || return 1
  [[ -z $commits ]]
}

# leads_into <link> <folder>: also where one of the two goes through another link, as with a home that is one.
leads_into() {
  local to
  [[ -L $1 ]] && to=$(readlink "$1") && [[ $to == /* ]] || return 1
  while to=${to%/*}; [[ -n $to ]]; do if [[ $to -ef $2 ]]; then return 0; fi; done
  return 1
}

uninstall() {
  local yes=false clone running="" tmp link links=() kept_files=() file answer keeps_clone=true sidebar="$dashboard/sidebar.sh"
  case $#:${1:-} in 0:) ;; 1:--yes) yes=true ;; *) wrong uninstall "uninstall doesn't know ${2:-$1}" ;; esac
  clone=$(cd -P "$(dirname "$self")/.." && pwd)
  # A name alone can be left on a pane where nothing runs anymore.
  running=$(in_each_herdr agent list | jq -rs '[.[].result.agents[]? | select(.agent_status != "unknown" or .agent) | .name // empty | select(test("-(coord|general)$"))] | unique | join(", ")' 2>/dev/null) || running=""
  [[ -z $running ]] || die "these still run with it, so nothing was changed: $running. Merge or push what their leads have, end each with /exit, then run this again"

  for link in "$HOME/.local/bin/coh" "$HOME/.local/bin/coordinator" "$HOME"/.claude/skills/* "$HOME"/.claude/themes/*.json "$data/coordinator.md" "$data/dashboard"; do
    if leads_into "$link" "$clone"; then links+=("$link"); fi
  done
  # From before the settings had their own folder: links to it.
  for link in "$old_data" "$older_data"; do
    if [[ -L $link && $link -ef $data ]] && is_own_link "$link"; then links+=("$link"); fi
  done
  # The one theme that the panes' program writes itself.
  file="$HOME/.claude/themes/co-herdr-theme.json"; [[ ! -f $file || -L $file ]] || links+=("$file")
  for file in "$HOME"/.local/bin/*.before-co-herdr* "$HOME"/.claude/{skills,themes}/*.before-co-herdr* "$data"/*.before-co-herdr*; do
    if [[ -e $file || -L $file ]]; then kept_files+=("$(short "$file")"); fi
  done
  ! is_only_ours "$clone" || keeps_clone=false
  tmp=$(mktemp -d) && [[ -n $tmp ]] || die "mktemp -d gave no folder"

  echo "This takes away:"
  if has_plugin; then echo "  - the plugin in herdr"; fi
  if has_key; then echo "  - the key in herdr's config"; fi
  if has_look; then echo "  - co-herdr's look in herdr's config"; fi
  echo "  - the command coh, its skills for Claude Code, and its other links"
  $keeps_clone || echo "  - co-herdr itself, in $(short "$clone")"
  echo "Your settings stay, and so do your projects, with every branch and worktree in them."
  if ! $yes; then
    [[ -t 0 ]] || die "there is no terminal to ask you in, so nothing was changed. To go ahead without being asked: coh uninstall --yes"
    printf 'Go ahead? [y/N] '
    read -r answer || answer=n
    case $answer in [yY] | [yY][eE][sS]) ;; *) rm -rf "$tmp"; echo "Nothing was changed."; return 1 ;; esac
  fi
  echo

  # herdr first: its key and its bar would go on calling what is gone.
  remove_key "$tmp" || echo "The key is still in herdr's config, as $why: take it out by hand"
  if has_look; then "$sidebar" --remove || true; fi
  reload_config
  if has_plugin; then herdr plugin uninstall "$plugin_id" >/dev/null || echo "herdr still has the plugin. To take it away: herdr plugin uninstall $plugin_id"; fi
  rm -rf "$tmp"
  for link in ${links[@]+"${links[@]}"}; do rm -f "$link"; done
  if ! $keeps_clone; then rm -rf "$HOME/.local/share/co-herdr"; fi

  echo "co-herdr is uninstalled. Still there:"
  echo "  - your settings, rules and lists: $(short "$data")"
  if $keeps_clone; then echo "  - the clone in $(short "$clone"), as you made it or worked in it"; fi
  if [[ ${#kept_files[@]} -gt 0 ]]; then
    echo "  - yours, moved out of the way when it was installed. You can give them their names back:"
    printf '      %s\n' "${kept_files[@]}"
  fi
  echo "  - herdr, Claude Code and the other tools, herdr's hook and skill in Claude Code, and ~/.local/bin on your PATH"
}
# has_look: whether the lines of `coh sidebar --write` are in herdr's config.
has_look() { [[ -r $herdr_config ]] && grep '^[^#]*/coh bar"' "$herdr_config" >/dev/null; }
