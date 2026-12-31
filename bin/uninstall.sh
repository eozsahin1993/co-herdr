# shellcheck shell=bash disable=SC2154  # some variables are bin/heel's
# Sourced by bin/heel for `heel uninstall`: takes away what install.sh and get.sh put in place for Heel
# itself, after a yes. Never the user's: their settings, rules and lists stay, and so do their projects with all
# branches and worktrees, a clone of Heel that isn't surely as get.sh made it, and the tools, which other
# things may use.
# shellcheck source=bin/key.sh
source "$(dirname "$self")/key.sh"

# is_clone <folder>: a git clone of its own, not a plain copy that sits in some other repo.
is_clone() {
  local top
  top=$(git -C "$1" rev-parse --show-toplevel 2>/dev/null) && [[ $top -ef $1 ]]
}

# is_only_ours <clone>: whether it's the one that get.sh made, in $place, and all in it is surely ours: a file by the name that we
# give it, and a commit because GitHub has it. If not, $theirs says why it stays. What git can't tell isn't sure either.
is_only_ours() {
  local files hooks trees github refs ref id commits known=(refs/remotes/origin/main)
  theirs="you made it yourself"
  place=$HOME/.local/share/heel
  [[ -d $place && ! -L $place && $1 -ef $place ]] && is_clone "$1" || return 1
  theirs="it may have files of yours in it"
  # Also those that git ignores, and those whose changes it was told not to show.
  files=$(git -C "$1" status --porcelain --ignored --untracked-files=all | sed -E "/^!! dashboard\/bin\/((heel|heel-panes|settings)-[0-9a-f]{12}|tried|failed|unused)\$/d" \
    && git -C "$1" ls-files -v | sed -E '/^H /d; s/^. /& /') || return 1
  if [[ -n $files ]]; then theirs+=", such as $(head -n 1 <<<"${files#???}" | cut -c 1-80)"; return 1; fi
  hooks=$(find "$1/.git/hooks" -mindepth 1 ! -name '*.sample' 2>/dev/null) || [[ ! -e $1/.git/hooks ]] || return 1
  if [[ -n $hooks ]]; then theirs+=", such as .git/hooks/$(head -n 1 <<<"${hooks##*/}")"; return 1; fi
  theirs="there may be another worktree of it"
  trees=$(git -C "$1" worktree list --porcelain) && [[ $(grep -c '^worktree ' <<<"$trees") == 1 ]] || return 1
  theirs="GitHub couldn't be asked now whether it has all that is in there"
  github=$(GIT_TERMINAL_PROMPT=0 git -C "$1" -c http.lowSpeedLimit=1000 -c http.lowSpeedTime=10 ls-remote origin 2>/dev/null) && [[ -n $github ]] || return 1
  theirs="it may have a commit, a branch or a tag that GitHub doesn't have"
  refs=$(git -C "$1" for-each-ref --format='%(objectname) %(refname)') || return 1
  while read -r id ref; do
    case $ref in
      refs/remotes/origin/*) ;;
      refs/heads/*) awk -v ref="$ref" '$2 == ref { found = 1 } END { exit !found }' <<<"$github" || return 1 ;;
      refs/tags/*) grep -xF "$id"$'\t'"$ref" <<<"$github" >/dev/null || return 1 ;;
      *) return 1 ;;  # such as a stash
    esac
  done <<<"$refs"
  # A commit can also be one that nothing leads to anymore, here or at GitHub, where a branch it was pushed to can be gone. So what
  # counts is main, which only grows, and what GitHub has now. A release that heel update got is on no branch that this clone knows.
  while read -r id; do known+=("$id"); done < <(cut -f 1 <<<"$github" | git -C "$1" cat-file --batch-check='%(objecttype) %(objectname)' | sed -nE 's/^(commit|tag) //p')
  commits=$(git -C "$1" log --format=%h --all --reflog --not "${known[@]}") && [[ -z $commits ]]
}

# leads_into <link> <folder>: also where one of the two goes through another link, as with a home that is one.
leads_into() {
  local to
  [[ -L $1 ]] && to=$(readlink "$1") && [[ $to == /* ]] || return 1
  while to=${to%/*}; [[ -n $to ]]; do if [[ $to -ef $2 ]]; then return 0; fi; done
  return 1
}

uninstall() {
  local yes=false clone place running="" tmp link links=() kept_files=() file answer keeps_clone=true theirs="" sidebar="$dashboard/sidebar.sh"
  case $#:${1:-} in 0:) ;; 1:--yes) yes=true ;; *) wrong uninstall "uninstall doesn't know ${2:-$1}" ;; esac
  clone=$(cd -P "$(dirname "$self")/.." && pwd)
  # A name alone can be left on a pane where nothing runs anymore.
  running=$(in_each_herdr agent list | jq -rs '[.[].result.agents[]? | select(.agent_status != "unknown" or .agent) | .name // empty | select(test("-(coord|general)$"))] | unique | join(", ")' 2>/dev/null) || running=""
  [[ -z $running ]] || die "these still run with it, so nothing was changed: $running. Merge or push what their leads have, end each with /exit, then run this again"

  for link in "$HOME/.local/bin/heel" "$HOME"/.claude/skills/* "$HOME"/.claude/themes/*.json "$data/coordinator.md" "$data/dashboard"; do
    if leads_into "$link" "$clone"; then links+=("$link"); fi
  done
  # The link to the settings, where they are looked for without XDG_CONFIG_HOME.
  if [[ -L $home_data && $(readlink "$home_data") == "$data" ]]; then links+=("$home_data"); fi
  # The one theme that the panes' program writes itself.
  file="$HOME/.claude/themes/heel-theme.json"; [[ ! -f $file || -L $file ]] || links+=("$file")
  # What install.sh links to that one for a session that still has a fixed color.
  for link in "$HOME/.claude/themes/"heel-{blue,teal,purple,amber}{,-light}.json; do
    if [[ -L $link && $(readlink "$link") == heel-theme.json ]]; then links+=("$link"); fi
  done
  for file in "$HOME"/.local/bin/*.before-heel* "$HOME"/.claude/{skills,themes}/*.before-heel* "$data"/*.before-heel*; do
    if [[ -e $file || -L $file ]]; then kept_files+=("$(short "$file")"); fi
  done
  ! is_only_ours "$clone" || keeps_clone=false
  tmp=$(mktemp -d) && [[ -n $tmp ]] || die "mktemp -d gave no folder"

  echo "This takes away:"
  if has_plugin; then echo "  - the plugin in herdr"; fi
  if has_key; then echo "  - the key in herdr's config"; fi
  if has_look; then echo "  - Heel's look in herdr's config"; fi
  echo "  - the command heel, its skills for Claude Code, and its other links"
  $keeps_clone || echo "  - Heel itself, in $(short "$clone")"
  ! $keeps_clone || echo "Heel itself stays in $(short "$clone"), as $theirs."
  echo "Your settings stay, and so do your projects, with every branch and worktree in them."
  if ! $yes; then
    [[ -t 0 ]] || die "there is no terminal to ask you in, so nothing was changed. To go ahead without being asked: heel uninstall --yes"
    printf 'Go ahead? [y/N] '
    read -r answer || answer=n
    case $answer in [yY] | [yY][eE][sS]) ;; *) rm -rf "$tmp"; echo "Nothing was changed."; return 1 ;; esac
  fi
  echo

  # herdr first: its key and its bar would go on calling what is gone.
  remove_key "$tmp" || echo "The key is still in herdr's config, as $why: take it out by hand"
  # That needs Heel's program, which can be missing. So what counts is whether it's gone, whatever the reason.
  if has_look; then
    "$sidebar" --remove || true
    if has_look; then
      echo "Heel's look is still in $(short "$herdr_config"), and herdr goes on running \"heel bar\" for it. Take it out by hand: the lines from \"# Heel: names only\" to \"panel_bg\". Then run: herdr server reload-config"
    fi
  fi
  reload_config
  if has_plugin; then herdr plugin uninstall "$plugin_id" >/dev/null || echo "herdr still has the plugin. To take it away: herdr plugin uninstall $plugin_id"; fi
  rm -rf "$tmp"
  for link in ${links[@]+"${links[@]}"}; do rm -f "$link"; done
  if ! $keeps_clone; then rm -rf "$place"; fi

  echo "Heel is uninstalled. Still there:"
  echo "  - your settings, rules and lists: $(short "$data")"
  if $keeps_clone; then echo "  - Heel itself, in $(short "$clone"), as $theirs"; fi
  if [[ ${#kept_files[@]} -gt 0 ]]; then
    echo "  - yours, moved out of the way when it was installed. You can give them their names back:"
    printf '      %s\n' "${kept_files[@]}"
  fi
  echo "  - herdr, Claude Code and the other tools, herdr's hook and skill in Claude Code, and ~/.local/bin on your PATH"
}
# has_look: whether the lines of `heel sidebar --write` are in herdr's config.
has_look() { [[ -r $herdr_config ]] && grep '^[^#]*/heel bar"' "$herdr_config" >/dev/null; }
