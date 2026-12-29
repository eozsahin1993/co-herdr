#!/usr/bin/env bash
# Install Heel, from nothing to the command heel:
#
#   curl -fsSL https://raw.githubusercontent.com/eozsahin1993/herdr-heel/main/get.sh | bash
#
# It looks at what is there, says what it's going to do, and asks once, in the terminal, before it
# changes anything. Then, only where it's missing:
#   - Claude Code, with its own installer
#   - herdr, gh, git and jq: with Homebrew, or else from where each is published
#   - Heel itself, its latest release, in ~/.local/share/heel, linked in by its install.sh
#   - herdr's hook in Claude Code's settings, by herdr itself
#   - "onboarding = false" in herdr's config, if it has none: its welcome would cover the coordinator
#   - ~/.local/bin on the PATH, with a line in your shell's own file
#   - Heel as a plugin in herdr, from its own folder. And a key for it, if you say yes to that too
# What is there is used as it is, and never upgraded. So running it again only does what is left, as
# after it was stopped halfway. It never uses sudo, and sends nothing but the requests for the downloads:
# what it runs is told not to report anything either.
#
#   ... | bash -s -- --yes        don't ask: needed where there is no terminal, as in CI
#   ... | bash -s -- --dry-run    only say what it would do
#   ... | bash -s -- --main       Heel's main instead of its latest release, for work on it
#   <folder>/get.sh --here        the Heel this file is in, as it is, instead of getting one: for
#                                 what brings its own, such as a herdr plugin. With --yes too, it asks nothing
#   <folder>/get.sh --plugin      what `herdr plugin install` runs, which has asked the user already. So it
#                                 only asks if it needs more than Heel itself, and gets the latest Heel
#                                 if there is one. Everything ends up where it does without herdr
#
# The same steps by hand are in docs/install.md.
# All of it is in functions, and the last line starts them: a download that breaks off runs nothing.

if [ -z "${BASH_VERSION:-}" ]; then echo "Heel: this needs bash. Pipe it into bash, not sh" >&2; exit 1; fi
set -uo pipefail

# What the project is called, its command, and where it is. The rest of this script goes by these.
name=Heel cmd=heel github=https://github.com/eozsahin1993/herdr-heel
repo_url=${HEEL_REPO:-$github}  # another one for the tests
# And what it was called until January 2027. bin/old-names.sh knows more, but this file comes alone.
old_name=co-herdr old_cmd=coh oldest_cmd=coordinator
HEEL_ONLY_IN=${HEEL_ONLY_IN:-${COH_ONLY_IN:-}}
# set_cmd: the command of the version in $clone. One from before the new name has only the old one.
set_cmd() { if [[ ! -e $clone/bin/heel && -x $clone/bin/$old_cmd ]]; then cmd=$old_cmd; else cmd=heel; fi; }
by_hand=$github/blob/main/docs/install.md

# --- What it says ---

say() { printf '%s\n' "$*"; }
# stop <why, and what to do>...: a line each.
stop() { calm; printf '\n' >&2; printf '%s\n' "$@" >&2; exit 1; }
# short <path>: with ~ for the home folder.
short() { case $1 in "$HOME"/*) printf '~%s' "${1#"$HOME"}" ;; *) printf '%s' "$1" ;; esac; }
# list <word>...: a, b and c
list() {
  local all="" n=$# i=0 word
  for word in "$@"; do
    i=$((i + 1))
    if [[ $i -eq 1 ]]; then all=$word; elif [[ $i -eq $n ]]; then all+=" and $word"; else all+=", $word"; fi
  done
  printf '%s' "$all"
}
# warn <what>: it didn't work, but the rest does without.
warn() { calm; say "  $1"; }
name_of() { if [[ $1 == claude ]]; then printf 'Claude Code'; else printf '%s' "$1"; fi; }

# busy <what>: shows that this is at work, until calm. Only in a terminal does it move.
spinner=""
busy() {
  if [[ ! -t 1 ]]; then say "  $1..."; return; fi
  (
    trap 'exit 0' TERM
    from=$SECONDS
    while kill -0 $$ 2>/dev/null; do  # not on its own, if this was killed
      for sign in ⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏; do
        printf '\r\033[K%s %s · %s s' "$sign" "$1" $((SECONDS - from))
        sleep 0.1
      done
    done
  ) &
  spinner=$!
}
calm() {
  [[ -n $spinner ]] || return 0
  kill "$spinner" 2>/dev/null; wait "$spinner" 2>/dev/null
  spinner=""
  printf '\r\033[K'
}
ok() { say "✓ $1"; }

# step <what it is while it runs> <function> [<argument>...]: its output is only shown if it fails.
step() {
  local what=$1 status=0
  shift
  busy "$what"
  "$@" </dev/null >"$temp/log" 2>&1 || status=$?
  calm
  [[ $status -ne 0 ]] || return 0
  {
    printf '\n✗ %s didn'"'"'t work. The last it said:\n\n' "$what"
    tail -n 12 "$temp/log" | sed 's/^/    /'
    printf '\nWhat was done before this stays. Once it'"'"'s sorted out, run the same command again: it goes on from there.\n'
    printf 'By hand instead: %s\n' "$by_hand"
  } >&2
  exit 1
}

# --- What is there ---

# has <tool>
has() {
  # A Mac has a stand-in for git, which only offers to install Apple's tools.
  if [[ $1 == git && $system == Darwin && $(command -v git) == /usr/bin/git ]]; then has_apples_git || return 1; fi
  command -v "$1" >/dev/null 2>&1
}
# The folder that xcode-select names can be gone, as after an upgrade of macOS.
has_apples_git() { local at; at=$(xcode-select -p 2>/dev/null) && [[ -n $at && -x $at/usr/bin/git ]]; }
has_terminal() { { : </dev/tty; } 2>/dev/null; }
# Homebrew, where this user may install with it.
has_brew() {
  local cellar
  [[ $(id -u) -ne 0 ]] && command -v brew >/dev/null 2>&1 && cellar=$(brew --cellar 2>/dev/null) && [[ -w $cellar ]]
}

# find_clone: where Heel is, in $clone: wherever the command leads, or in our place, from a run
# that was stopped before it was linked.
clone="" from_before=false
find_clone() {
  local link to mine=""
  if $here; then
    [[ -f ${BASH_SOURCE[0]:-} ]] && mine=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd) && [[ -x $mine/install.sh && -x $mine/bin/$cmd ]] \
      || stop "--here is for the get.sh in a folder with $name in it. Nothing was changed."
  fi
  for link in "$bin/$cmd" "$(command -v "$cmd")" "$bin/$old_cmd" "$(command -v "$old_cmd")" "$bin/$oldest_cmd"; do
    if to=$(readlink "$link" 2>/dev/null) && [[ $to == /*/bin/* && -x $to && -x ${to%/bin/*}/install.sh ]]; then
      clone=${to%/bin/*}
      [[ $link != "$bin/$oldest_cmd" ]] || from_before=true
      break
    fi
  done
  if $from_before; then return; fi
  if $here; then
    [[ -z $clone || $clone -ef $mine ]] \
      || stop "$name is in $(short "$clone") already. Nothing was changed." "To use the one in $(short "$mine") instead: $(short "$mine")/install.sh --main"
    clone=$mine
  fi
  if [[ -n $clone ]]; then set_cmd; return; fi
  for to in "$place" "$old_place"; do
    if [[ ( -x $to/bin/$cmd || -x $to/bin/$old_cmd ) && -x $to/install.sh && -e $to/.git ]]; then clone=$to; set_cmd; return; fi
  done
  [[ ! -e $place && ! -L $place ]] \
    || stop "$(short "$place") is where $name goes, but something else is there. Nothing was changed." "Move it away, then run this again."
}
# is_linked: whether install.sh has nothing left to do. It may need herdr, for herdr's own skill.
is_linked() {
  local left
  has herdr && left=$("$clone/install.sh" --dry-run 2>/dev/null) && ! grep '^would' <<<"$left" >/dev/null
}

# shell_file: the file this user's shell reads in a new terminal window. Fails for one we don't know.
shell_file() {
  local file
  case ${SHELL##*/} in
    zsh) printf '%s' "${ZDOTDIR:-$HOME}/.zshrc" ;;
    fish)
      file=${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d
      if [[ -e $file/$old_name.fish ]]; then printf '%s' "$file/$old_name.fish"; else printf '%s' "$file/heel.fish"; fi ;;
    bash)
      if [[ $system != Darwin ]]; then printf '%s' "$HOME/.bashrc"; return; fi
      # A Mac's windows are login shells. They read the first of these, so a new one would hide the next.
      for file in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do
        if [[ -e $file ]]; then printf '%s' "$file"; return; fi
      done
      printf '%s' "$HOME/.bash_profile" ;;
    *) return 1 ;;
  esac
}
# puts_bin_on_path <file>: whether it does so already.
puts_bin_on_path() { grep -E '^[^#]*(PATH.*\.local/bin|\.local/bin.*PATH|fish_add_path.*\.local/bin)' "$1" >/dev/null 2>&1; }

# can_write <file>: or make it, if there is none.
can_write() {
  local at=$1
  while [[ ! -e $at && ! -L $at ]]; do at=$(dirname "$at"); done
  [[ -w $at ]]
}
# shellcheck disable=SC2016  # your shell reads $HOME, not this
path_line() { if [[ $path_file == *.fish ]]; then printf 'fish_add_path "$HOME/.local/bin"'; else printf 'export PATH="$HOME/.local/bin:$PATH"'; fi; }

# latest <repo's address>: the tag of its latest release.
latest() {
  local url
  url=$(curl -fsSLI --retry 2 --connect-timeout 10 --max-time 30 -o /dev/null -w '%{url_effective}' "$1/releases/latest") || return 1
  [[ ${url##*/tag/} =~ ^[A-Za-z]*-?v?[0-9]+\.[0-9]+(\.[0-9]+)?$ ]] || { echo "no release at $1"; return 1; }
  printf '%s' "${url##*/tag/}"
}

# --- What it does ---

fetch() { curl -fsSL --proto '=https' --retry 2 --connect-timeout 10 --max-time 900 -o "$2" "$1"; }
# is_whole <file> <list of checksums> <its name there>
is_whole() {
  local want got
  want=$(awk -v name="$3" '$2 == name || $2 == "*" name { print $1; exit }' "$2")
  got=$({ sha256sum "$1" 2>/dev/null || shasum -a 256 "$1"; } | awk '{ print $1 }')
  [[ ${#want} -eq 64 && $got == "$want" ]] || { echo "the checksum of $3 is wrong, so it wasn't installed"; return 1; }
}
# put <file> <tool>: into ~/.local/bin, whole or not at all.
put() {
  local new=$bin/.$2.new
  [[ ! -e $bin/$2 && ! -L $bin/$2 ]] || { echo "$bin/$2 is in the way: move it away first"; return 1; }
  mkdir -p "$bin" && rm -f "$new" && cp "$1" "$new" && chmod 755 "$new" || return 1
  # Tried in that folder, as some systems run nothing in the one for temporary files.
  "$new" --version || { rm -f "$new"; echo "this $2 doesn't run here"; return 1; }
  mv "$new" "$bin/$2"
}
got() { hash -r; has "$1" || { echo "$1 still isn't there"; return 1; }; }

# Only that one: not what is there, nor what depends on it.
get_with_brew() {
  HOMEBREW_NO_INSTALL_UPGRADE=1 HOMEBREW_NO_INSTALLED_DEPENDENTS_CHECK=1 HOMEBREW_NO_INSTALL_CLEANUP=1 \
    HOMEBREW_NO_ENV_HINTS=1 NONINTERACTIVE=1 brew install --formula "$1" && got "$1"
}
get_jq() {
  local tag url machine=$arch
  [[ $arch != x86_64 ]] || machine=amd64
  if [[ $system == Darwin ]]; then machine=macos-$machine; else machine=linux-$machine; fi
  url=https://github.com/jqlang/jq
  tag=$(latest "$url") && url=$url/releases/download/$tag || return 1
  fetch "$url/sha256sum.txt" "$temp/jq.sums" && fetch "$url/jq-$machine" "$temp/jq" \
    && is_whole "$temp/jq" "$temp/jq.sums" "jq-$machine" && put "$temp/jq" jq && got jq
}
get_gh() {
  local tag url name=$arch
  [[ $arch != x86_64 ]] || name=amd64
  url=https://github.com/cli/cli
  tag=$(latest "$url") && url=$url/releases/download/$tag || return 1
  if [[ $system == Darwin ]]; then name=gh_${tag#v}_macOS_$name file=$name.zip; else name=gh_${tag#v}_linux_$name file=$name.tar.gz; fi
  fetch "$url/gh_${tag#v}_checksums.txt" "$temp/gh.sums" && fetch "$url/$file" "$temp/$file" \
    && is_whole "$temp/$file" "$temp/gh.sums" "$file" || return 1
  mkdir "$temp/gh" || return 1
  if [[ $system == Darwin ]]; then unzip -q "$temp/$file" -d "$temp/gh"; else tar -xzf "$temp/$file" -C "$temp/gh"; fi || return 1
  put "$temp/gh/$name/bin/gh" gh && got gh
}
get_herdr() { fetch https://herdr.dev/install.sh "$temp/herdr.sh" && HERDR_INSTALL_DIR=$bin sh "$temp/herdr.sh" && got herdr; }
get_claude() { fetch https://claude.ai/install.sh "$temp/claude.sh" && bash "$temp/claude.sh" && got claude; }
# Apple's installer asks in a window of its own, and says nothing here.
get_git() {
  local waited=0
  xcode-select --install || true  # it fails if its window is open already
  until has_apples_git || [[ -x /Library/Developer/CommandLineTools/usr/bin/git ]]; do
    sleep 3; waited=$((waited + 3))
    [[ $waited -lt 3600 ]] || { echo "Apple's command line tools, which git comes with, aren't there after an hour"; return 1; }
  done
  has_apples_git || { echo "Apple's tools are there, but this Mac looks for them in $(xcode-select -p). To correct that: sudo xcode-select --reset"; return 1; }
  got git
}

# Next to its place first, so that what is in its place is always whole.
get_heel() {
  mkdir -p "${place%/*}" || return 1
  find "${place%/*}" -maxdepth 1 -name "${place##*/}.new.*" -mmin +60 -exec rm -rf {} +  # of a run that was killed
  half=$(mktemp -d "$place.new.XXXXXX") || return 1
  git clone --quiet --origin origin --single-branch --branch main "$repo_url" "$half" || return 1
  if ! $main; then
    git -C "$half" fetch --quiet --force origin "refs/tags/$tag:refs/tags/$tag" \
      && git -C "$half" -c advice.detachedHead=false checkout --quiet --detach "refs/tags/$tag" || return 1
  fi
  [[ ! -e $place ]] || { echo "$place is there by now"; return 1; }
  chmod 755 "$half" && mv "$half" "$place"
}
# --main: it stays at the version it has. A new clone is at the right one already, and one that was found may
# be in use from another home, with an install.sh that would move it to the latest release.
link_in() { "$clone/install.sh" --main && [[ -x $bin/$cmd ]]; }
# is_version <what --version says>: whether that is a release.
is_version() { [[ $1 =~ ^("$name"|"$old_name")\ [0-9.]+$ ]]; }
add_hook() { mkdir -p "$HOME/.claude" && herdr integration install claude; }
skip_welcome() { mkdir -p "${herdr_config%/*}" && (set -C; echo 'onboarding = false' >"$herdr_config"); }
add_to_path() {
  mkdir -p "${path_file%/*}" || return 1
  # Ours must not end up behind a last line without an end.
  if [[ -s $path_file && -n $(tail -c 1 "$path_file") ]]; then printf '\n' >>"$path_file" || return 1; fi
  printf '\n# Where %s puts %s\n%s\n' "$name" "$cmd" "$(path_line)" >>"$path_file"
}

# lacks_plugin: whether herdr has Heel as a plugin from nowhere yet, and can have one. An old Heel has no
# manifest, and an old herdr no plugins.
lacks_plugin() {
  local id plugins=""
  if has herdr; then plugins=$(herdr plugin list --json 2>/dev/null) || return 1; fi
  if [[ -z $clone ]]; then return 0; fi
  id=$(sed -n 's/^id = "\([^"]*\)"$/\1/p' "$clone/herdr-plugin.toml" 2>/dev/null | head -n 1)
  [[ -n $id ]] && ! grep -E "\"plugin_id\": *\"$id\"" <<<"$plugins" >/dev/null
}
# offer_update: herdr has the plugin's latest version now, and the Heel that was here before may be older. Only one
# that is at a release, and never without a yes.
offer_update() {
  local now answer newest
  if ! $plugin || $dry || ! $was_there; then return 0; fi
  if git -C "$clone" symbolic-ref --quiet HEAD >/dev/null; then return 0; fi  # on a branch, even if that's at a release
  now=$("$clone/bin/$cmd" --version 2>/dev/null) && is_version "$now" || return 0
  newest=$(latest "$github" 2>/dev/null) && [[ ${now##* } != "${newest#v}" ]] || return 0
  if ! $yes; then
    has_terminal || return 0
    say
    printf '%s is here already, in %s, and %s is out. Update it? [Y/n] ' "$now" "$(short "$clone")" "${newest#v}" >/dev/tty
    read -r answer </dev/tty || answer=n
    case $answer in ''|[yY]|[yY][eE][sS]) ;; *) say "It stays at its version. To update it later: $cmd update"; return ;; esac
  fi
  [[ -n $temp ]] || temp=$(mktemp -d) || return 0
  busy "$name ${newest#v}"
  if "$clone/bin/$cmd" update </dev/null >"$temp/log" 2>&1; then calm; set_cmd; ok "$("$clone/bin/$cmd" --version 2>/dev/null)"
  else warn "It stays at its version: $(tail -n 1 "$temp/log" | sed "s/^$cmd: //")"; fi
}
# offer_key: a key in herdr's config, which a plugin can't bring. Only in a terminal, and only after a yes.
offer_key() {
  if $yes || $dry || [[ ! -r $clone/bin/key.sh ]] || ! has_terminal; then return 0; fi
  say
  "$clone/bin/$cmd" key --ask </dev/tty >/dev/tty 2>&1 || true
}

# --- All of it ---

# plan <what the user reads> <word for its step>
plan() { texts+=("$1"); todo+=("$2"); }

look() {
  local tool brewed=() released=() version
  have=() missing=() texts=() todo=() notes=() was_there=false
  for tool in claude herdr gh git jq; do
    if has "$tool"; then have+=("$(name_of "$tool")"); else missing+=("$tool"); fi
  done
  find_clone
  if $from_before; then
    stop "$name is in $(short "$clone") already, from before its first release, when its command was $oldest_cmd. Nothing was changed." \
      "To update it there: $github/blob/main/docs/commands.md#from-before-the-first-release"
  fi

  if [[ -n ${CLAUDE_CONFIG_DIR:-} && ${CLAUDE_CONFIG_DIR%/} != "$HOME/.claude" && ! $CLAUDE_CONFIG_DIR -ef $HOME/.claude ]]; then
    stop "Your Claude Code keeps its files in $(short "$CLAUDE_CONFIG_DIR") (CLAUDE_CONFIG_DIR), and $name only works with ~/.claude. Nothing was changed."
  fi

  if [[ ${#missing[@]} -gt 0 || -z $clone ]]; then
    has curl || stop "curl is missing, and everything here is downloaded with it. Nothing was changed." "Install it, then run this again."
    tag=$(latest "$github" 2>/dev/null) \
      || stop "Can't reach GitHub, so nothing was changed. Are you online?" "Then run the same command again."
  fi
  local with_brew=false
  if [[ ${#missing[@]} -gt 0 ]] && has_brew; then with_brew=true; fi
  for tool in ${missing[@]+"${missing[@]}"}; do
    if [[ $tool == claude ]]; then continue
    elif $with_brew; then brewed+=("$tool")
    elif [[ $tool == git && ( $system != Darwin || -n ${SSH_CONNECTION:-} ) ]] || { [[ $tool == git ]] && ! has_terminal; }; then no_git
    elif [[ $tool == gh || $tool == jq ]]; then released+=("$tool"); fi
  done
  [[ " ${missing[*]-} " != *" claude "* ]] || plan "get Claude Code, with its own installer from claude.ai" claude
  if [[ ${#brewed[@]} -gt 0 ]]; then plan "get $(list "${brewed[@]}"), with Homebrew" "brew ${brewed[*]}"
  elif [[ ${#missing[@]} -gt 0 ]]; then
    # git first: the rest can do without Apple's window.
    [[ " ${missing[*]} " != *" git "* ]] || plan "get git, with Apple's own installer: it asks you once more, in its window" git
    [[ " ${missing[*]} " != *" herdr "* ]] || plan "get herdr, with its own installer from herdr.dev, in $(short "$bin")" herdr
    [[ ${#released[@]} -eq 0 ]] || plan "get $(list "${released[@]}"), as released on GitHub, in $(short "$bin")" "released ${released[*]}"
  fi

  [[ -z $clone ]] || was_there=true
  if ! $was_there; then
    version=${tag#v}; ! $main || version="from main"
    if ! $main && [[ $tag =~ ^v0\.[0-3]\. ]]; then cmd=$old_cmd; fi  # the last ones by the old name
    plan "put $name $version in $(short "$place")" heel
    plan "link it in: the command $cmd in $(short "$bin"), its skills in ~/.claude, and a folder for your settings" link
  else
    version=$("$clone/bin/$cmd" --version 2>/dev/null) || version=$name
    if is_linked; then have+=("$version ($(short "$clone"))")
    else plan "link $version in, from $(short "$clone"): the command $cmd in $(short "$bin"), its skills in ~/.claude, and a folder for your settings" link; fi
  fi
  local hooks="claude: not installed"
  if has herdr && ! hooks=$(herdr integration status 2>/dev/null); then
    notes+=("Your herdr can't say whether its hook for Claude Code is there. It may be older than $name needs, which is tested with 0.9.5: update herdr then, and run this again.")
  elif grep '^claude: not installed' <<<"$hooks" >/dev/null; then plan "add herdr's hook to Claude Code's settings, ~/.claude/settings.json" hook; fi
  if [[ ! -e $herdr_config && ! -L $herdr_config ]]; then plan "turn off herdr's welcome screen, in $(short "$herdr_config")" welcome; fi
  # As that plugin, herdr is just about to add it by itself.
  if ! $plugin && lacks_plugin; then
    plan "add it to herdr as a plugin, so that coordinators come back by themselves after a restart" plugin
  fi
  if $on_path; then return; fi
  if ! path_file=$(shell_file); then notes+=("For $cmd alone to work, put $(short "$bin") on the PATH of your shell, ${SHELL##*/}.")
  elif puts_bin_on_path "$path_file"; then return
  elif can_write "$path_file"; then
    plan "put $(short "$bin") on your PATH, with a line in $(short "$path_file")" path
  else notes+=("For $cmd alone to work, add this to your shell's settings, as $(short "$path_file") can't be written: $(path_line)"); fi
}
# git needs the system's own package manager, and so the user's password. On a Mac, someone at its screen.
no_git() {
  local how="with your system's package manager" sudo="sudo "
  [[ $(id -u) -ne 0 ]] || sudo=""
  if [[ $system == Darwin ]]; then how="xcode-select --install   # at the Mac's own screen: it asks in a window"
  elif command -v apt-get >/dev/null 2>&1; then how="${sudo}apt-get update && ${sudo}apt-get install -y git"
  elif command -v dnf >/dev/null 2>&1; then how="${sudo}dnf install -y git"
  elif command -v pacman >/dev/null 2>&1; then how="${sudo}pacman -S git"
  elif command -v zypper >/dev/null 2>&1; then how="${sudo}zypper install git"
  elif command -v apk >/dev/null 2>&1; then how="${sudo}apk add git"; fi
  stop "git is missing, and only your system can install it. Nothing was changed. Install it:" "" "    $how" "" "Then run the same command again."
}

show_plan() {
  local i note
  [[ ${#have[@]} -eq 0 ]] || say "You have:  $(list "${have[@]}")"
  say "This will:"
  for i in "${!texts[@]}"; do say "  $((i + 1)). ${texts[$i]}"; done
  case " ${todo[*]}" in
    *" brew "*) say "No sudo, and nothing you have is upgraded, except by Homebrew: itself, and what these need." ;;
    *) say "No sudo, and nothing you have is upgraded." ;;
  esac
  for note in ${notes[@]+"${notes[@]}"}; do say; say "$note"; done
  say
}

# needs_a_yes: whether there is more to do than what someone who installs the plugin has said yes to.
needs_a_yes() {
  local each
  if ! $plugin; then return 0; fi
  for each in "${todo[@]}"; do case $each in heel|link) ;; *) return 0 ;; esac; done
  return 1
}

# ask: the answer comes from the terminal, as the script itself comes through the pipe.
ask() {
  local answer soon=1
  if ! has_terminal; then
    stop "There is no terminal to ask you in, so nothing was changed." "To go ahead without being asked, add --yes: curl ... | bash -s -- --yes"
  fi
  [[ -t 1 ]] || show_plan >/dev/tty  # they have to see what they say yes to
  # What was typed before the question is no answer to it. (bash 3.2 only waits whole seconds.)
  [[ ${BASH_VERSINFO[0]} -lt 4 ]] || soon=0.1
  while read -r -t "$soon" answer </dev/tty; do :; done
  while true; do
    printf 'Go ahead? [Y/n] ' >/dev/tty
    if ! read -r answer </dev/tty; then answer=n; say; fi
    case $answer in
      ''|[yY]|[yY][eE][sS]) say; return ;;
      [nN]|[nN][oO]) say "Nothing was changed."; exit 1 ;;
      *) say "Please type y or n." ;;
    esac
  done
}

do_it() {
  local each tool file
  for each in "${todo[@]}"; do
    case $each in
      claude) step "Claude Code" get_claude; ok "Claude Code $(claude --version 2>/dev/null | awk '{ print $1; exit }')" ;;
      brew\ *|released\ *)
        for tool in ${each#* }; do
          if [[ $each == brew* ]]; then step "$tool, with Homebrew" get_with_brew "$tool"; else step "$tool" "get_$tool"; fi
          hash -r; ok "$tool$(version_of "$tool")"
        done ;;
      git) say "Apple asks in a window of its own: click Install there."; step "waiting for Apple's installer (to stop: Ctrl-C)" get_git; ok "git$(version_of git)" ;;
      herdr) step herdr get_herdr; hash -r; ok "herdr$(version_of herdr)" ;;
      heel) step "$name" get_heel; clone=$place; set_cmd; ok "$("$clone/bin/$cmd" --version 2>/dev/null || echo $name)" ;;
      link)
        step "linking it in" link_in; ok "linked in"
        # What it moved out of the way, and what it couldn't do. The rest of its notes are this script's own steps, or heel init's.
        grep -E '^(kept|missing|note|removed|moved) |^         ' "$temp/log" | grep -vE "gh isn't logged in|integration for Claude Code|isn't on your PATH" | sed 's/^/  /' ;;
      plugin)
        lacks_plugin || continue
        busy "the plugin in herdr"
        # From Heel's own folder, so that an update of Heel is one of the plugin too.
        if herdr plugin link "$clone" </dev/null >"$temp/log" 2>&1; then calm; ok "the plugin in herdr"
        else warn "herdr didn't take the plugin, so coordinators don't come back by themselves. It said: $(tail -n 1 "$temp/log")"; fi ;;
      hook) step "herdr's hook" add_hook; ok "herdr's hook" ;;
      welcome) step "herdr's welcome screen" skip_welcome; ok "herdr's welcome screen is off" ;;
      path) step "PATH" add_to_path; ok "PATH, from your next terminal window on" ;;
    esac
  done
}
version_of() { "$1" --version 2>/dev/null | sed -nE '1s/^[^0-9]*([0-9][0-9.]*).*/ \1/p'; }

# next: the one thing to do now, in a form that works in this window.
next() {
  local run=$cmd project="" where note
  $on_path || run=$(short "$bin")/$cmd
  if $plugin && [[ ! -e $clone/bin/open.sh ]]; then
    say "The plugin needs a newer $name than the one in $(short "$clone"). To update that one: $run update"
  elif $plugin; then
    say "Ready. In herdr, go to a pane in your project, and:"
    say
    if where=$("$clone/bin/$cmd" key --words 2>/dev/null); then say "    press $where"; else say "    type $run open"; fi
  else
    # Run in a project: then it's that one.
    if where=$(git rev-parse --show-toplevel 2>/dev/null) && git rev-parse --verify --quiet HEAD >/dev/null && [[ ! $where -ef $HOME && ! $where -ef $clone ]]; then
      project=$(short "$where")
      [[ ! $project =~ [^A-Za-z0-9_./~+-] ]] || project=$(printf '%q' "$where")
    fi
    if [[ -n $project ]]; then say "Next, for the project in this folder:"; else say "Next, with the path of your project:"; fi
    say
    say "    $run init ${project:-~/code/website}"
  fi
  for note in ${notes[@]+"${notes[@]}"}; do say; say "$note"; done
  ! $plugin || say
}

clean_up() {
  calm
  [[ -z ${temp:-} ]] || rm -rf "$temp"
  [[ -z ${half:-} || ! -d $half ]] || rm -rf "$half"
}
interrupted() {
  trap - INT TERM HUP
  exec 1>&3 2>&4  # a step's output goes to its log, and this comes in the middle of one
  calm
  if [[ -z $temp ]]; then printf '\nStopped. Nothing was changed.\n' >&2
  else printf '\nStopped. Run the same command again, and it goes on from there.\n' >&2; fi
  exit 130
}

main() {
  local yes=false dry=false arg
  main=false here=false plugin=false
  for arg in "$@"; do
    case $arg in
      --yes|-y) yes=true ;;
      --dry-run) dry=true ;;
      --main) main=true ;;
      --here) here=true ;;
      --plugin) plugin=true ;;
      *) echo "usage: get.sh [--yes] [--dry-run] [--main | --here] [--plugin]" >&2; exit 2 ;;
    esac
  done
  # herdr keeps what a plugin's install prints to itself, unless it fails. Without a terminal, it only does what needs no yes.
  if $plugin; then
    if has_terminal; then exec </dev/tty >/dev/tty 2>&1; fi
  fi
  [[ -n ${HOME:-} && -d $HOME ]] || { echo "$name: HOME isn't set to a folder" >&2; exit 1; }
  # As the other scripts do, for tests: never a home outside that folder.
  if [[ -n ${HEEL_ONLY_IN:-} && $(cd -P "$HOME" && pwd)/ != "$(cd -P "$HEEL_ONLY_IN" 2>/dev/null && pwd || echo /nowhere)"/* ]]; then
    echo "$name: $HOME is outside $HEEL_ONLY_IN (HEEL_ONLY_IN), so nothing was read or written" >&2; exit 1
  fi
  system=$(uname -s) arch=$(uname -m)
  case $arch in aarch64) arch=arm64 ;; amd64) arch=x86_64 ;; esac
  [[ $system == Darwin || $system == Linux ]] || stop "$name runs on a Mac or Linux, not on $system. On Windows, use WSL."
  [[ $arch == arm64 || $arch == x86_64 ]] || stop "$name runs on ARM and x86-64, not on $arch."
  [[ $(id -u) -ne 0 || -z ${SUDO_USER:-} ]] || stop "Run this without sudo: it installs into your own home folder, and needs no more."

  bin=$HOME/.local/bin place=$HOME/.local/share/heel old_place=$HOME/.local/share/$old_name
  herdr_config=${HERDR_CONFIG_PATH:-${XDG_CONFIG_HOME:-$HOME/.config}/herdr/config.toml}
  path_file="" tag="" temp="" half=""
  on_path=true
  case ":$PATH:" in *":$bin:"*) ;; *) on_path=false PATH=$bin:$PATH ;; esac
  export PATH GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND="${GIT_SSH_COMMAND:-ssh -o BatchMode=yes}"  # nothing asks but this
  export GH_TELEMETRY=0 HOMEBREW_NO_ANALYTICS=1 DISABLE_TELEMETRY=1 DO_NOT_TRACK=1
  exec 3>&1 4>&2
  trap clean_up EXIT
  trap interrupted INT TERM HUP

  say
  say "$name: herdr manages your agents. $name manages your tasks."
  say
  busy "looking at what you have"; look; calm
  if [[ ${#todo[@]} -eq 0 ]]; then
    say "Everything is there: $(list "${have[@]}")."
    offer_update; offer_key
    say
    next; return
  fi
  if needs_a_yes || $dry; then show_plan; fi
  if $dry; then say "Only a look: nothing was changed."; return; fi
  if needs_a_yes && ! $yes; then ask; fi
  temp=$(mktemp -d) || stop "Couldn't make a temporary folder, so nothing was changed."
  do_it
  offer_update; offer_key
  say
  next
}

# In braces, as bash runs those only once it has read the last one.
{ main "$@"; }
