#!/usr/bin/env bash
# get.sh, the script that people pipe into their shell, on a made-up machine: what is on it is only
# what a check puts there. Homebrew, the downloads and the tools they bring are stand-ins, and so is
# the release of Heel, which is this checkout. tools/run.sh from-nothing does it with the real ones.
# shellcheck disable=SC2016,SC2088  # the $ and ~ in quotes are for the stand-ins, and as get.sh prints them

# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl

system=$(uname -s) arch=$(uname -m)
case $arch in aarch64) arch=arm64 ;; amd64) arch=x86_64 ;; esac

# machine [<tool>...]: a new, empty home, $home, and a PATH with only the system's own tools and these.
machine() {
  local tool home=${home:-machine}
  [[ -n $T && -d $T && ! -e $T/machine ]] || fail "no temp folder, or a second machine in one check"
  export HOME="$T/$home" XDG_CONFIG_HOME="$T/$home/.config" HERDR_CONFIG_PATH="$T/$home/.config/herdr/config.toml"
  export TMPDIR="$T/tmp"
  mkdir "$HOME" "$T/bin" "$T/web" "$T/got" "$TMPDIR"
  for tool in $system_tools; do
    if [[ -n $(type -P "$tool") && $tool != xc* ]]; then ln -s "$(type -P "$tool")" "$T/bin/$tool"; fi
  done
  real_git=$(type -P git) real_jq=$(type -P jq) real_curl=$(PATH=${PATH#"$root/tests/fakes:"} type -P curl)
  web
  for tool in "$@"; do put_tool "$tool" "$T/bin"; done
  heel_repo
  export SHELL=/bin/zsh PATH="$T/bin"
  no_other_heel
  cd "$HOME" || exit 1
  unset ZDOTDIR CLAUDE_CONFIG_DIR SSH_CONNECTION
}

# put_tool <name> <folder>: a stand-in, or the real one where Heel's own scripts need it.
put_tool() {
  case $1 in
    git) printf '#!/bin/sh\necho "git $*" >>"%s/calls"\nexec "%s" "$@"\n' "$FAKE" "$real_git" >"$2/git" ;;
    jq) printf '#!/bin/sh\nexec "%s" "$@"\n' "$real_jq" >"$2/jq" ;;
    herdr)
      cat >"$2/herdr" <<HERDR
#!/bin/sh
echo "herdr \$*" >>"$FAKE/calls"
case "\$*" in
  --version) echo "herdr 0.9.5" ;;
  --skill) echo skill ;;
  "integration status") if [ -e "\$HOME/.claude/hooks/herdr" ]; then echo "claude: current (v11)"; else echo "claude: not installed (x)"; fi ;;
  "plugin list --json") echo "{\"result\":{\"plugins\":[\$(cat "$FAKE/plugins" 2>/dev/null)]}}" ;;
  "plugin link "*) [ -e "\$3/herdr-plugin.toml" ] || exit 1; echo '{"plugin_id":"heel"}' >"$FAKE/plugins" ;;
  "config check") echo "config: ok" ;;
  "server reload-config" | "--session default server reload-config") ;;
  "session list --json") echo '{"sessions":[{"name":"default","running":true}]}' ;;
  "integration install claude") [ -d "\$HOME/.claude" ] || exit 1; mkdir -p "\$HOME/.claude/hooks"; echo hook >"\$HOME/.claude/hooks/herdr" ;;
  *) echo "herdr \$*" >>"$FAKE/unknown"; exit 64 ;;
esac
HERDR
      ;;
    gh) printf '#!/bin/sh\n[ "$GH_TELEMETRY" = 0 ] || echo "gh $*, with telemetry" >>"%s/unknown"\necho "gh version 1.2.3"\n' "$FAKE" >"$2/gh" ;;
    *) printf '#!/bin/sh\necho "%s version 1.2.3"\n' "$1" >"$2/$1" ;;
  esac
  chmod +x "$2/$1"
}
# homebrew: here too, with a folder it may write in.
homebrew() {
  mkdir -p "$T/cellar"
  cat >"$T/bin/brew" <<BREW
#!/bin/bash
echo "brew \$*" >>"$FAKE/calls"
[ "\$HOMEBREW_NO_ANALYTICS" = 1 ] || echo "brew \$*, with analytics" >>"$FAKE/unknown"
case "\$*" in
  --cellar) echo "$T/cellar" ;;
  "install --formula "*)
    [ ! -e "$FAKE/brew-fails-\$3" ] || { echo "Error: no bottle for \$3"; exit 1; }
    cp "$T/got/\$3" "$T/bin/\$3" ;;
  *) echo "brew \$*" >>"$FAKE/unknown"; exit 64 ;;
esac
BREW
  chmod +x "$T/bin/brew"
}

# web: the addresses that get.sh asks, in $T/web, and a curl that only knows those.
web() {
  local tool name file
  for tool in git jq gh herdr claude; do put_tool "$tool" "$T/got"; done
  cat >"$T/bin/curl" <<CURL
#!/bin/bash
url=\${*: -1}
echo "curl \$url" >>"$FAKE/calls"
[[ ! -e $FAKE/slow || \$url != *\$(cat "$FAKE/slow" 2>/dev/null) ]] || sleep 3
[[ \$url != */panes-newest/key || ! -e $FAKE/pointer-moves ]] || { rm "$FAKE/pointer-moves"; printf 404; exit 22; }
[[ \$url != */panes-* || ! -e $FAKE/refuses ]] || { cat "$FAKE/refuses"; exit 22; }
[[ ! -e $FAKE/offline ]] || { echo "curl: (6) Could not resolve host" >&2; exit 6; }
case \$url in
  file://*) exec "$real_curl" "\$@" ;;
  */eozsahin1993/herdr-heel/releases/latest) printf '%s' "\${url%/latest}/tag/\$(cat "$T/latest" 2>/dev/null || echo v0.1.0)"; exit ;;
  */jqlang/jq/releases/latest) printf '%s' "\${url%/latest}/tag/jq-1.8.2"; exit ;;
  */cli/cli/releases/latest) printf '%s' "\${url%/latest}/tag/v2.108.0"; exit ;;
esac
while [[ \$# -gt 1 ]]; do [[ \$1 != -o ]] || out=\$2; shift; done
[[ -e $T/web/\${url#https://} ]] || { echo "curl: (22) 404 \$url" >&2; exit 22; }
cp "$T/web/\${url#https://}" "\$out"
CURL
  chmod +x "$T/bin/curl"
  mkdir -p "$T/web/herdr.dev" "$T/web/claude.ai"
  printf 'mkdir -p "$HERDR_INSTALL_DIR" && cp "%s/got/herdr" "$HERDR_INSTALL_DIR/herdr"\n' "$T" >"$T/web/herdr.dev/install.sh"
  printf 'mkdir -p "$HOME/.local/bin" "$HOME/.claude" && cp "%s/got/claude" "$HOME/.local/bin/claude"\n' "$T" >"$T/web/claude.ai/install.sh"
  local machine=${arch/x86_64/amd64}
  # jq: one file
  file="$T/web/github.com/jqlang/jq/releases/download/jq-1.8.2"; mkdir -p "$file"
  if [[ $system == Darwin ]]; then name=jq-macos-$machine; else name=jq-linux-$machine; fi
  cp "$T/got/jq" "$file/$name"; sums "$file" "$name" >"$file/sha256sum.txt"
  # gh: in a folder of its own, packed
  file="$T/web/github.com/cli/cli/releases/download/v2.108.0"; mkdir -p "$file"
  if [[ $system == Darwin ]]; then name=gh_2.108.0_macOS_$machine; else name=gh_2.108.0_linux_$machine; fi
  mkdir -p "$T/pack/$name/bin"; cp "$T/got/gh" "$T/pack/$name/bin/gh"
  if [[ $system == Darwin ]]; then (cd "$T/pack" && python3 -I -m zipfile -c "$file/$name.zip" "$name"); name+=.zip
  else tar -czf "$file/$name.tar.gz" -C "$T/pack" "$name"; name+=.tar.gz; fi
  sums "$file" "$name" >"$file/gh_2.108.0_checksums.txt"
}
sums() { (cd "$1" && { sha256sum "$2" 2>/dev/null || shasum -a 256 "$2"; }); }

# heel_repo: this checkout as the repository that get.sh clones, released as 0.1.0, and one commit more on main.
heel_repo() {
  export HEEL_REPO="$T/source"
  copy_checkout "$HEEL_REPO"
  "$real_git" init -q "$HEEL_REPO"
  "$real_git" -C "$HEEL_REPO" symbolic-ref HEAD refs/heads/main
  "$real_git" -C "$HEEL_REPO" add -A; "$real_git" -C "$HEEL_REPO" commit -q -m Heel
  "$real_git" -C "$HEEL_REPO" tag v0.1.0
  "$real_git" -C "$HEEL_REPO" commit -q --allow-empty -m more
  # The panes' program, where dashboard/fetch.sh looks for it.
  export HEEL_PANES_URL="file://$T/panes"
  local key folder name
  key=${program##*-} folder="$T/panes/panes-${program##*-}"; mkdir -p "$folder"
  [[ -n $key ]] || fail "the panes' program has no key"
  mkdir -p "$T/panes/panes-newest"; echo "$key" >"$T/panes/panes-newest/key"
  for name in macos-arm64 macos-x86_64 linux-arm64 linux-x86_64; do cp "$program" "$folder/heel-$name"; sums "$folder" "heel-$name"; done >"$folder/SHA256SUMS"
}
copy_checkout() { mkdir -p "$1"; (cd "$root" && "$real_git" ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$1"; }

snapshot() { find "$HOME" -path '*/.git/*' -prune -o -print | sort | while IFS= read -r p; do if [[ -L $p ]]; then echo "$p -> $(readlink "$p")"; elif [[ -f $p ]]; then echo "$p $(cksum <"$p")"; else echo "$p"; fi; done; }
unchanged() { equals "$(snapshot)" "$before"; nothing_temporary; }
nothing_temporary() { equals "$(ls -A "$TMPDIR"; find "$HOME" -maxdepth 1 -name ".heel-get*")" ""; }

# piped [<option>...]: as someone types it, in a terminal. Their answers are in the array $answers: a text, and what they type then.
answers=()
piped() { python3 -I "$root/tests/terminal.py" ${answers[@]+"${answers[@]}"} -- bash -c 'cat "$1" | bash -s -- "${@:2}"' _ "$root/get.sh" "$@"; }
# without_terminal [<option>...]
without_terminal() { python3 -I "$root/tests/terminal.py" --none -- bash -c 'cat "$1" | bash -s -- "${@:2}"' _ "$root/get.sh" "$@"; }
yes() { answers=("Go ahead?" '\r'); }
# yes_to_all: but no key in herdr, which is a question of its own.
yes_to_all() { yes; answers+=("A key for it" 'n\r'); }
bin() { printf '%s' "$HOME/.local/bin"; }
all_there() {
  local tool
  for tool in claude herdr gh git jq heel; do PATH="$(bin):$PATH" command -v "$tool" >/dev/null || fail "no $tool" "output: $out"; done
  equals "$(PATH="$(bin):$PATH" heel --version)" "Heel 0.1.0"
  [[ -r $HOME/.claude/skills/heel/SKILL.md && -r $HOME/.claude/skills/herdr/SKILL.md ]] || fail "the skills aren't linked"
  [[ -e $HOME/.claude/hooks/herdr ]] || fail "herdr's hook isn't there"
  equals "$(cat "$HOME/.config/herdr/config.toml")" "onboarding = false"
  nothing_temporary
}
# again_nothing: another run has nothing to do, and does nothing.
again_nothing() {
  local before; before=$(snapshot)
  answers=(); passes piped
  has "Everything is there: "; lacks "Go ahead?"
  unchanged
}

from_nothing_with_homebrew() {
  machine git; homebrew; yes_to_all
  passes piped
  has "You have:  git"
  has "get herdr, gh and jq, with Homebrew"; has "get Claude Code, with its own installer"
  has "put Heel 0.1.0 in ~/.local/share/heel"; has "with a line in ~/.zshrc"
  has "add it to herdr as a plugin"; has "No key. For one later: heel key --write"
  lacks "command not found"
  all_there
  called "herdr plugin link $HOME/.local/share/heel"
  has "✓"; has "~/.local/bin/heel init ~/code/website"
  equals "$(grep -c 'PATH="$HOME/.local/bin:$PATH"' "$HOME/.zshrc")" 1
  equals "$(grep '^brew install' "$FAKE/calls" | xargs -n4 | sort | paste -sd, -)" "brew install --formula gh,brew install --formula herdr,brew install --formula jq"
  again_nothing
  # In a new window, heel is on the PATH.
  PATH="$(bin):$PATH" passes piped; has "    heel init ~/code/website"
}

from_nothing_without_homebrew() {
  machine git; yes_to_all
  passes piped
  has "get herdr, with its own installer from herdr.dev"; has "get gh and jq, as released on GitHub"
  all_there
  [[ -x $(bin)/gh && -x $(bin)/jq && -x $(bin)/herdr ]] || fail "they aren't in ~/.local/bin"
  again_nothing
}

only_what_is_missing_is_got() {
  machine git jq herdr claude; homebrew; yes_to_all
  passes piped
  has "You have:  Claude Code, herdr, git and jq"; has "get gh, with Homebrew"
  all_there
  equals "$(grep -c '^brew install' "$FAKE/calls")" 1
}

# As after a `git pull`: the look says that it would link it in, and leaves the download to after the yes.
a_look_gets_no_program() {
  local before bin; machine git; yes_to_all; passes piped
  bin="$HOME/.local/share/heel/dashboard/bin"; rm -r "$bin"; before=$(snapshot)
  answers=(); passes piped --dry-run; has "link Heel 0.1.0 in, from ~/.local/share/heel"; has "Only a look"; unchanged
  answers=("Go ahead?" 'n\r'); exits 1 piped; has "Nothing was changed."; unchanged; [[ ! -e $bin ]] || fail "it got the program"
  yes; passes piped; all_there
}

no_changes_nothing() {
  machine git; local before; before=$(snapshot)
  answers=("Go ahead?" 'n\r'); exits 1 piped; has "Nothing was changed."; unchanged
  # The next command, pasted along with this one, is no yes. Nor is the end of the input, or Ctrl-C.
  answers=("Go ahead?" 'heel init ~/code/website\r' "y or n" 'no\r'); exits 1 piped; has "Please type y or n"; unchanged
  answers=("Go ahead?" '\x04'); exits 1 piped; has "Nothing was changed."; unchanged
  answers=("Go ahead?" '\x03'); exits 130 piped; has "Nothing was changed."; unchanged
  answers=(); passes piped --dry-run; has "Only a look"; unchanged
  exits 2 piped --nonsense; unchanged
}

# As an impatient Enter while it still looks, or an empty line pasted along with the command.
what_was_typed_before_the_question_is_no_answer() {
  machine git; touch "$FAKE/slow"; local before; before=$(snapshot)
  answers=("looking at" '\r\ry\r' "Go ahead?" 'n\r'); exits 1 piped; has "Nothing was changed."; unchanged
}

without_a_terminal_it_needs_yes() {
  machine git; local before; before=$(snapshot)
  exits 1 without_terminal; has "There is no terminal to ask you in, so nothing was changed"; has "--yes"; unchanged
  passes without_terminal --yes; all_there
  lacks $'\r'
}

without_a_network_nothing_changes() {
  machine git; touch "$FAKE/offline"; local before; before=$(snapshot)
  yes_to_all; answers=(); exits 1 piped; has "Can't reach GitHub, so nothing was changed"; unchanged
  # With everything there, it needs none.
  rm "$FAKE/offline"; yes_to_all; passes piped
  touch "$FAKE/offline"; again_nothing
}

# What a broken connection leaves of the script: each of these is its first part.
a_download_that_breaks_off_runs_nothing() {
  machine git; local before lines n size; before=$(snapshot)
  lines=$(wc -l <"$root/get.sh") size=$(wc -c <"$root/get.sh")
  for ((n = 1; n < lines; n += 9)); do head -n "$n" "$root/get.sh" | python3 -I "$root/tests/terminal.py" --none -- bash -s -- --yes >/dev/null 2>&1; done
  for n in 2 3 5 8 11 14 15 16 17 18 30; do head -c $((size - n)) "$root/get.sh" >"$T/part"; bash "$T/part" --yes </dev/null >/dev/null 2>&1; done
  unchanged
  [[ ! -s $FAKE/calls ]] || fail "it ran something: $(cat "$FAKE/calls")"
}

a_wrong_checksum_is_not_installed() {
  machine git; yes
  echo "changed on the way" >>"$(find "$T/web/github.com/cli" -name 'gh_*arm64*' -o -name 'gh_*amd64*' | head -1)"
  exits 1 piped
  has "gh didn't work"; has "is wrong, so it wasn't installed"; has "it goes on from there"
  [[ ! -e $(bin)/gh ]] || fail "it's there all the same"
  find "$(bin)" -name '.gh*' | grep . && fail "a part of it is left"
  return 0
}

# publishes <file>: that is Heel's newest program now, with the right checksum.
publishes() {
  local folder name; for folder in "$T/panes/panes-"*; do [[ $folder == *-newest ]] || break; done
  for name in macos-arm64 macos-x86_64 linux-arm64 linux-x86_64; do cp "$1" "$folder/heel-$name"; sums "$folder" "heel-$name"; done >"$folder/SHA256SUMS"
}
# What get.sh runs is what CI has published, and all of it.
only_a_whole_program_that_knows_the_word_is_run() {
  machine git jq herdr gh claude; local before; before=$(snapshot)
  printf '#!/bin/sh\necho "$*" >>"%s/old-ran"\necho "usage: heel" >&2; exit 1\n' "$FAKE" >"$T/old"; publishes "$T/old"
  exits 1 without_terminal --yes; has "Heel's installer is being renewed right now, so nothing was changed"; lacks "usage: heel"; unchanged
  equals "$(cat "$FAKE/old-ran")" get
  printf '#!/bin/sh\n: >"%s/ran"\n' "$FAKE" >"$T/old"; echo "echo half" >>"$(find "$T/panes" -name "heel-$([[ $system == Darwin ]] && echo macos || echo linux)-$arch")"
  exits 1 without_terminal --yes; has "What came from GitHub is broken, so nothing was changed"; unchanged; equals "$(cat "$FAKE/old-ran")" get
  publishes "$T/old"; : >"$(find "$T/panes" -name SHA256SUMS)"; exits 1 without_terminal --yes; has "is broken"; [[ ! -e $FAKE/ran ]] || fail "it ran without a checksum"
  # The pointer to it is gone for a moment while CI puts a new one there.
  publishes "$program"; touch "$FAKE/pointer-moves"; passes without_terminal --yes; has "linked in"
}
what_is_published_wrong_is_said_so() {
  machine git jq herdr gh claude; local before key="$T/panes/panes-newest/key"; before=$(snapshot)
  # One that the system ends, as a Mac does with what it doesn't trust.
  printf '#!/bin/sh\nkill -9 $$\n' >"$T/killed"; publishes "$T/killed"
  exits 1 without_terminal --yes; has "Heel's program doesn't run on this system, so nothing was changed"; unchanged
  # Nothing, or a page to log in to this network.
  : >"$key"; exits 1 without_terminal --yes; has "Can't reach GitHub"; unchanged
  echo "<html>Welcome to our hotel</html>" >"$key"; exits 1 without_terminal --yes; has "Can't reach GitHub"; unchanged
  rm "$key"; exits 1 without_terminal --yes; has "Heel's installer is being renewed right now"; lacks "Can't reach"; unchanged
  # As by a proxy. That one doesn't go away in ten minutes.
  printf 403 >"$FAKE/refuses"; exits 1 without_terminal --yes; has "as the server answered with the error 403"; lacks "renewed"; unchanged
}

# As where /tmp is mounted so: a stand-in for chmod that lets no file there run.
where_nothing_runs_in_the_temporary_folder_it_goes_on() {
  machine git jq herdr gh claude; local real before; real=$(readlink "$T/bin/chmod"); rm "$T/bin/chmod"
  printf '#!/bin/sh\ncase $2 in "%s"/*) exec "%s" "$@" ;; esac\n' "$HOME" "$real" >"$T/bin/chmod"; "$real" 755 "$T/bin/chmod"
  before=$(snapshot); passes without_terminal --dry-run; has "Only a look: nothing was changed"; unchanged
  printf '#!/bin/sh\n' >"$T/none"; cp "$T/bin/chmod" "$T/some"; cat "$T/none" >"$T/bin/chmod"
  exits 1 without_terminal --yes; has "Heel's program doesn't run on this system, so nothing was changed"; unchanged
  cat "$T/some" >"$T/bin/chmod"
  if [[ $(id -u) != 0 ]]; then
    "$real" 500 "$HOME"; exits 1 without_terminal --yes; "$real" 700 "$HOME"; has "runs in none of the folders for it"; unchanged
  fi
  passes without_terminal --yes; all_there
}
a_folder_for_temporary_files_without_its_whole_path_is_emptied_too() {
  machine git jq herdr gh claude; mkdir "$HOME/tmp"
  TMPDIR=tmp passes without_terminal --dry-run; has "Only a look"; equals "$(ls -A "$HOME/tmp")" ""
}

it_goes_on_where_it_was_stopped() {
  machine git; homebrew; yes
  touch "$FAKE/brew-fails-gh"
  exits 1 piped
  has "Error: no bottle for gh"; has "By hand instead: "
  [[ ! -e $HOME/.local/share/heel ]] || fail "it went on without gh"
  rm "$FAKE/brew-fails-gh"; : >"$FAKE/calls"; yes_to_all
  passes piped
  has "get gh and jq, with Homebrew"; lacks "get Claude Code"
  not_called "brew install --formula herdr"
  all_there; again_nothing
}

# As with Ctrl-C while it clones: nothing half is in its place.
stopped_while_cloning_nothing_half_is_left() {
  machine git jq herdr gh claude
  sed 's|^exec|case "$1" in clone) sleep 30 ;; esac\nexec|' "$T/bin/git" >"$T/slow" && cat "$T/slow" >"$T/bin/git"
  answers=("Go ahead?" '\r' " Heel ·" '\x03'); exits 130 piped
  has "Stopped. Run the same command again"
  equals "$(ls -A "$HOME/.local/share")" ""
  put_tool git "$T/bin"; yes_to_all
  passes piped; all_there; again_nothing
  # Killed between the clone and the links: that clone is used.
  mv "$(bin)/heel" "$T/old-heel"; mv "$HOME/.claude/skills" "$T/old-skills"; : >"$FAKE/calls"; yes
  passes piped; has "link Heel 0.1.0 in"; not_called "git clone"; all_there
}

stopped_while_it_looks_it_says_only_that() {
  machine git jq herdr gh claude; local before; before=$(snapshot); echo /herdr-heel/releases/latest >"$FAKE/slow"
  answers=("looking at" '\x03'); exits 130 piped; has "Stopped. Nothing was changed."; lacks "Can't reach"; lacks "Go ahead?"; unchanged
  rm "$FAKE/slow"; yes_to_all; passes piped
  # And it asks nothing after that, as Enter would be a yes to it.
  before=$(snapshot); echo /herdr-heel/releases/latest >"$FAKE/slow"
  answers=("looking for a newer version" '\x03'); exits 130 piped; has "Stopped. Nothing was changed."; lacks "A key for it"; unchanged
}
# By Ctrl-\ too. And with its window closed, where nobody can be told any more.
stopped_in_any_way_it_leaves_nothing_temporary() {
  machine git jq herdr gh claude; local before; before=$(snapshot); echo /panes-newest/key >"$FAKE/slow"
  answers=("getting Heel's installer" '\x1c'); is_cut_off; unchanged
  answers=("getting Heel's installer" close); is_cut_off; unchanged
  echo /herdr-heel/releases/latest >"$FAKE/slow"
  answers=("looking at" close); is_cut_off; unchanged
  sed 's|^exec|case "$1" in clone) sleep 30 ;; esac\nexec|' "$T/bin/git" >"$T/slow" && cat "$T/slow" >"$T/bin/git"
  answers=("Go ahead?" '\r' " Heel ·" close); is_cut_off; equals "$(ls -A "$HOME/.local/share")" ""
}
# is_cut_off: it ends, and soon nothing temporary is left: a closed window doesn't wait for what ran in it.
is_cut_off() {
  local n by=piped; "$by" >/dev/null 2>&1; [[ $? -ne 124 ]] || fail "it went on"
  for ((n = 0; n < 100; n++)); do [[ -n $(ls -A "$TMPDIR") ]] || return 0; sleep 0.1; done; nothing_temporary
}
stopped_while_it_updates_it_asks_nothing_more() {
  machine git jq herdr gh claude; used_before; answers=("A key for it" 'n\r'); passes installed_plugin
  "$real_git" -C "$HEEL_REPO" tag v0.2.0; echo v0.2.0 >"$T/latest"; local config; config=$(cat "$HERDR_CONFIG_PATH")
  sed 's|^exec|case "$*" in *fetch*) sleep 30 ;; esac\nexec|' "$T/bin/git" >"$T/slow" && cat "$T/slow" >"$T/bin/git"
  answers=("Update it? [Y/n]" '\r' " Heel 0.2.0 ·" '\x03'); exits 130 installed_plugin
  has "Stopped. Run the same command again"; lacks "A key for it"; lacks "The update didn't work"
  equals "$(cat "$HERDR_CONFIG_PATH")" "$config"; nothing_temporary
}
# In another window, or as the whole session ends: not only what runs at that moment ends, but get.sh too.
killed_it_ends_with_all_it_started() {
  machine git jq herdr gh claude; local signal pid n
  sed 's|^exec|case "$1" in clone) echo $$ >"'"$T"'/clones"; exec sleep 30 ;; esac\nexec|' "$T/bin/git" >"$T/slow" && cat "$T/slow" >"$T/bin/git"
  for signal in TERM HUP; do
    setsid_bash "$root/get.sh" --yes </dev/null >"$T/log" 2>&1 & pid=$!
    for ((n = 0; n < 300; n++)); do [[ ! -s $T/clones ]] || break; sleep 0.1; done
    [[ -s $T/clones ]] || fail "it never cloned: $(cat "$T/log")"
    kill "-$signal" "$pid"; wait "$pid"; equals "$?" 130
    grep -q "Stopped. Run the same command again" "$T/log" || fail "it doesn't say so: $(cat "$T/log")"
    ! kill -0 "$(cat "$T/clones")" 2>/dev/null || fail "the clone goes on after $signal"
    equals "$(ls -A "$HOME/.local/share")" ""; nothing_temporary; rm "$T/clones"
  done
}
# In a group of its own, where HUP isn't ignored, as for a command in the background.
setsid_bash() { exec perl -e '$SIG{HUP} = $SIG{INT} = "DEFAULT"; setpgrp; exec "bash", @ARGV' "$@"; }

# clone_at <folder>: Heel installed by hand there, from its main.
clone_at() { "$real_git" clone -q "$HEEL_REPO" "$1"; GH_TELEMETRY=0 "$1/install.sh" --main >/dev/null 2>&1; }

an_install_that_is_there_stays_as_it_is() {
  machine git jq herdr claude; homebrew
  clone_at "$T/mine/heel"
  yes_to_all; passes piped
  has "Heel 0.1.0 and 1 commit since"; has "($T/mine/heel)"
  lacks "put Heel"; lacks "link "; has "add it to herdr as a plugin"
  [[ ! -e $HOME/.local/share/heel ]] || fail "it installed a second one"
  equals "$(readlink "$(bin)/heel")" "$T/mine/heel/bin/heel"
  equals "$("$real_git" -C "$T/mine/heel" symbolic-ref --short HEAD)" main
  again_nothing
}

# As in a throwaway home, with the heel of the real one on the PATH. That clone has an install.sh from before
# it left a clone in use alone: it would move this one to the release.
one_in_use_from_another_home_keeps_its_version() {
  machine git jq herdr gh claude
  # An older install.sh goes to the latest release each time, unless it's told not to.
  awk '{ print } /^here=/ { print "[[ \" $* \" == *\" --main \"* || \" $* \" == *\" --dry-run \"* ]] || git -C \"$here\" checkout --quiet --detach v0.1.0" }' \
    "$HEEL_REPO/install.sh" >"$T/older"
  ! cmp -s "$T/older" "$HEEL_REPO/install.sh" || fail "install.sh has changed, so this no longer makes an older one"
  cat "$T/older" >"$HEEL_REPO/install.sh"; "$real_git" -C "$HEEL_REPO" commit -q -am older
  clone_at "$T/mine/heel"
  local first was; first=$(bin) was=$("$real_git" -C "$T/mine/heel" rev-parse HEAD)
  export HOME="$T/second" XDG_CONFIG_HOME="$T/second/.config" HERDR_CONFIG_PATH="$T/second/.config/herdr/config.toml"
  mkdir "$HOME"; cd "$HOME" || exit 1
  PATH="$first:$PATH" passes without_terminal --yes
  has "link Heel 0.1.0 and 2 commits since ("; has "in, from $T/mine/heel"
  equals "$("$real_git" -C "$T/mine/heel" symbolic-ref --short HEAD) $("$real_git" -C "$T/mine/heel" rev-parse HEAD)" "main $was"
  equals "$(readlink "$(bin)/heel")" "$T/mine/heel/bin/heel"
  answers=("A key for it" 'n\r'); passes piped; again_nothing
}

# Only 0.4.0 can bring that over, so what it installs goes there first. That one is a stand-in here.
one_from_before_0_4_0_is_said_to_need_an_update() {
  machine git jq herdr gh claude
  local at="$T/then"; "$real_git" clone -q "$HEEL_REPO" "$at"
  # It has no program, and doesn't look for an install from before it: it brings that over.
  cat >"$at/install.sh" <<'END'
#!/usr/bin/env bash
[[ " $* " != *" --dry-run "* ]] || exit 0
echo "note     0.4.0 was here"
mkdir -p "$HOME/.local/bin" && ln -s "$(cd "$(dirname "$0")" && pwd)/bin/heel" "$HOME/.local/bin/heel"
END
  "$real_git" -C "$at" commit -q -am "Heel 0.4.0"; "$real_git" -C "$HEEL_REPO" fetch -q "$at" HEAD:refs/tags/v0.4.0
  mkdir -p "$HOME/.claude/co-herdr"; ln -s "$T/co-herdr/roles/coordinator.md" "$HOME/.claude/co-herdr/coordinator.md"
  yes_to_all; passes piped; has "version  v0.4.0 for now"; has "then run: heel update"; has "note     0.4.0 was here"; lacks "command not found"
  equals "$("$real_git" -C "$HOME/.local/share/heel" describe --tags --exact-match)" v0.4.0
}

something_else_in_its_place_is_left_alone() {
  machine git jq herdr gh claude; mkdir -p "$HOME/.local/share/heel"; echo mine >"$HOME/.local/share/heel/notes"
  local before; before=$(snapshot)
  exits 1 piped; has "~/.local/share/heel is where Heel goes, but something else is there"; unchanged
}

git_that_only_the_system_can_install_is_named() {
  machine jq; printf '#!/bin/sh\n[ "$1" = -m ] && echo x86_64 || echo Linux\n' >"$T/uname"
  rm "$T/bin/uname"; cp "$T/uname" "$T/bin/uname"; chmod +x "$T/bin/uname"
  printf '#!/bin/sh\n' >"$T/bin/apt-get"; chmod +x "$T/bin/apt-get"
  local before; before=$(snapshot)
  exits 1 piped; has "git is missing, and only your system can install it"; has "sudo apt-get install -y git"; unchanged
  # From a folder with Heel in it too, whose program can't be known without git.
  copy_checkout "$T/plugins/heel"
  exits 1 without_terminal_at "$T/plugins/heel" --here --yes; has "git is missing"; lacks "command not found"; unchanged
}
# without_terminal_at <folder> [<option>...]: the get.sh in there.
without_terminal_at() { python3 -I "$root/tests/terminal.py" --none -- "$1/get.sh" "${@:2}"; }

git_on_a_mac_comes_from_apple() {
  machine jq herdr gh claude
  rm "$T/bin/uname"; printf '#!/bin/sh\n[ "$1" = -m ] && echo arm64 || echo Darwin\n' >"$T/bin/uname"
  printf '#!/bin/sh\necho "xcode-select $*" >>"%s/calls"\ncase $1 in -p) echo "%s/apple" ;; --install) mkdir -p "%s/apple/usr/bin"; cp "%s/got/git" "%s/apple/usr/bin/git"; cp "%s/got/git" "%s/bin/git" ;; esac\n' "$FAKE" "$T" "$T" "$T" "$T" "$T" "$T" >"$T/bin/xcode-select"
  chmod +x "$T/bin/uname" "$T/bin/xcode-select"
  # Its window needs someone in front of this Mac.
  local before; before=$(snapshot)
  SSH_CONNECTION="1.2.3.4 5 6.7.8.9 22" exits 1 piped; has "xcode-select --install   # at the Mac's own screen"
  exits 1 without_terminal --yes; has "at the Mac's own screen"; unchanged; not_called "xcode-select --install"
  yes_to_all; passes piped
  has "get git, with Apple's own installer"; has "Apple asks in a window of its own"
  called "xcode-select --install"; all_there
}
# The git that a Mac has without Apple's tools only opens their window. So the one that looks for this folder's program isn't asked.
without_apples_tools_its_git_is_never_asked() {
  machine jq; copy_checkout "$T/plugins/heel"
  rm "$T/bin/uname"; printf '#!/bin/sh\n[ "$1" = -m ] && echo arm64 || echo Darwin\n' >"$T/bin/uname"
  printf '#!/bin/sh\nexit 2\n' >"$T/bin/xcode-select"; chmod +x "$T/bin/uname" "$T/bin/xcode-select"
  PATH="$T/bin:/usr/bin" without_terminal_at "$T/plugins/heel" --here --dry-run >/dev/null 2>&1; called "panes-newest/key"
}

with_sudo_it_stops() {
  machine git; rm "$T/bin/id"; printf '#!/bin/sh\necho 0\n' >"$T/bin/id"; chmod +x "$T/bin/id"
  local before; before=$(snapshot)
  SUDO_USER=you exits 1 piped; has "without sudo"; unchanged
}

a_home_outside_the_tests_is_refused() {
  machine git; mkdir "$T/other"
  HEEL_ONLY_IN="$T/other" exits 1 piped; has "so nothing was read or written"
}

piped_into_another_shell_it_says_so() {
  local sh
  for sh in dash busybox; do
    if [[ -n $(type -P "$sh") ]]; then
      if [[ $sh == busybox ]]; then sh="busybox sh"; fi
      # shellcheck disable=SC2086
      out=$($sh <"$root/get.sh" 2>&1); status=$?
      equals "$status" 1; has "Pipe it into bash"
    fi
  done
}

# path_line <shell> <system> <file with it, from HOME>: where the line for the PATH goes.
path_line() {
  export SHELL=/usr/bin/$1
  rm "$T/bin/uname"; printf '#!/bin/sh\n[ "$1" = -m ] && echo %s || echo %s\n' "$arch" "$2" >"$T/bin/uname"; chmod +x "$T/bin/uname"
  passes piped --dry-run
  has "with a line in ~/$3"
}
each_shell_gets_the_line_in_its_own_file() {
  machine git jq herdr gh claude
  path_line zsh Darwin .zshrc
  path_line bash Linux .bashrc
  path_line bash Darwin .bash_profile
  # A new .bash_profile would hide this one.
  touch "$HOME/.profile"; path_line bash Darwin .profile
  path_line fish Linux .config/fish/conf.d/heel.fish
  SHELL=/bin/tcsh passes piped --dry-run; lacks "on your PATH, with"; has "the PATH of your shell, tcsh"
}
# In a container nobody has set SHELL. Then it's the one that the system has for this user.
without_a_shell_in_the_environment_it_finds_it() {
  machine git jq herdr gh claude; unset SHELL
  passes piped --dry-run; lacks "your shell, ."
  case $(perl -e 'print((getpwuid($<))[8])') in */zsh | */bash) has "on your PATH, with a line in ~/." ;; esac
}
without_a_home_it_stops() {
  machine git jq herdr gh claude; local before; before=$(snapshot)
  exits 1 env -u HOME bash "$root/get.sh" --yes; has "HOME isn't set to a folder"; unchanged; [[ ! -s $FAKE/calls ]] || fail "it ran something"
  HOME="$T/none" exits 1 bash "$root/get.sh" --yes; has "HOME isn't set to a folder"; unchanged
}
what_is_in_no_encoding_stays_as_it_is() {
  machine git jq herdr gh claude; yes_to_all; local odd=$'# caf\xe9'
  printf '%s\n' "$odd" >"$HOME/.zshrc"; export PATH="$PATH:$T/caf"$'\xe9'
  passes piped; all_there; equals "$(head -1 "$HOME/.zshrc" | cksum)" "$(printf '%s\n' "$odd" | cksum)"; again_nothing
}

the_line_is_added_once_and_to_the_file_itself() {
  machine git jq herdr gh claude; yes_to_all
  mkdir "$T/dotfiles"; printf 'alias ll="ls -l"' >"$T/dotfiles/zshrc"; ln -s "$T/dotfiles/zshrc" "$HOME/.zshrc"
  passes piped
  [[ -L $HOME/.zshrc ]] || fail "the link to the dotfiles is gone"
  equals "$(cat "$HOME/.zshrc")" 'alias ll="ls -l"

# Where Heel puts heel
export PATH="$HOME/.local/bin:$PATH"'
  again_nothing
}

herdrs_own_config_is_left_alone() {
  machine git jq gh claude; homebrew; yes_to_all
  mkdir -p "$HOME/.config/herdr"; echo '[theme]' >"$HOME/.config/herdr/config.toml"
  passes piped; lacks "welcome screen"
  equals "$(cat "$HOME/.config/herdr/config.toml")" "[theme]"
}

files_that_were_moved_out_of_the_way_are_named() {
  machine git jq herdr gh claude; yes_to_all
  mkdir -p "$(bin)"; echo mine >"$(bin)/heel"
  passes piped; has "kept     $(bin)/heel.before-heel"; all_there
}

in_a_project_it_names_that_one() {
  machine git jq herdr gh claude; yes_to_all
  mkdir -p "$HOME/code"; cp -R "$repo" "$HOME/code/shop"; cp -R "$repo" "$HOME/code/my shop"
  cd "$HOME/code/shop" || exit 1
  passes piped; has "for the project in this folder"; has "heel init ~/code/shop"
  cd "$HOME/code/my shop" || exit 1; answers=()
  passes piped; has "heel init $HOME/code/my\\ shop"
}

# Such as one that Nix made.
a_shell_file_that_cant_be_written_ends_well() {
  machine git jq herdr gh claude; yes_to_all
  echo 'alias ll="ls -l"' >"$HOME/.zshrc"; chmod 444 "$HOME/.zshrc"
  [[ ! -w $HOME/.zshrc ]] || return 0  # root can always
  passes piped; lacks "on your PATH, with"
  has "as ~/.zshrc can't be written: export PATH="; has "heel init"; again_nothing
  # Nor if there is none, in a folder that can't be written to.
  mkdir "$T/zsh"; chmod 555 "$T/zsh"
  ZDOTDIR="$T/zsh" passes piped --dry-run; has "Everything is there"; has "/zsh/.zshrc can't be written: export PATH="
}

a_home_with_a_space_and_git_settings_of_ones_own() {
  home="my machine" machine git; yes_to_all
  # The first three are those of lib.sh.
  GIT_CONFIG_COUNT=4 GIT_CONFIG_KEY_3=clone.defaultRemoteName GIT_CONFIG_VALUE_3=upstream passes piped
  all_there; again_nothing
}

an_old_herdr_is_said_so() {
  machine git jq gh claude; yes
  printf '#!/bin/sh\n[ "$1" = --version ] && echo "herdr 0.1.0" || exit 2\n' >"$T/bin/herdr"; chmod +x "$T/bin/herdr"
  passes piped; has "this herdr can't print it"; has "It may be older than Heel needs"; has "heel init"
  [[ ! -e $HOME/.claude/skills/herdr/SKILL.md ]] || fail "it left an empty skill"
  lacks "A key for it"; lacks "as a plugin"
  put_tool herdr "$T/bin"; yes_to_all; passes piped; all_there; again_nothing
}

with_a_yes_there_is_a_key() {
  machine git jq herdr gh claude; answers=("Go ahead?" '\r' "A key for it, in herdr? ctrl+b, then shift+c" '\r')
  passes piped
  equals "$(grep -c '^command = "heel.open"$' "$HOME/.config/herdr/config.toml")" 1
  # Only a look never asks, not even with nothing left to do.
  PATH="$(bin):$PATH" heel key --remove >/dev/null; answers=(); passes piped --dry-run; lacks "A key for it"
  PATH="$(bin):$PATH" heel key --write >/dev/null
  called "herdr --session default server reload-config"
  again_nothing
}

# installed_plugin [<option>...]: as `herdr plugin install` runs it, from a folder of herdr's, after its own question.
installed_plugin() { (cd "$T/plugin" && python3 -I "$root/tests/terminal.py" ${answers[@]+"${answers[@]}"} -- bash get.sh --plugin); }
# used_before: herdr with its hook and a config, and heel's folder on the PATH: nothing is needed but Heel.
used_before() {
  copy_checkout "$T/plugin"
  mkdir -p "$HOME/.claude/hooks" "$HOME/.config/herdr"; touch "$HOME/.claude/hooks/herdr"
  echo "onboarding = false" >"$HOME/.config/herdr/config.toml"; PATH="$(bin):$PATH"
}

as_a_plugin_it_only_asks_about_the_key() {
  machine git jq herdr gh claude; used_before; answers=("A key for it" 'y\r')
  passes installed_plugin
  lacks "Go ahead?"; has "Ready. In herdr, go to a pane in your project"; has "    press ctrl+b, then shift+c"
  equals "$(readlink "$(bin)/heel")" "$HOME/.local/share/heel/bin/heel"
  # herdr adds it itself.
  not_called "plugin link"; lacks "add it to herdr"
  # The user's own key is the one it names.
  sed 's/^key = .*/key = "prefix+o"/' "$HOME/.config/herdr/config.toml" >"$T/config"; cp "$T/config" "$HOME/.config/herdr/config.toml"
  answers=(); passes installed_plugin; has "    press ctrl+b, then o"
}

a_newer_version_is_mentioned() {
  machine git jq herdr gh claude; yes_to_all; passes piped
  "$real_git" -C "$HEEL_REPO" tag v0.2.0; echo v0.2.0 >"$T/latest"; local before; before=$(snapshot)
  passes without_terminal; has "Heel 0.1.0 is here, in ~/.local/share/heel, and 0.2.0 is out. To update it: heel update"; unchanged
  answers=(); passes piped --yes; has "0.2.0 is out. To update it"; unchanged
  answers=(); passes piped; has "0.2.0 is out. To update it"; lacks "Update it?"; has "heel init"
}

as_a_plugin_it_updates_nothing_without_a_yes() {
  machine git jq herdr gh claude; used_before; answers=("A key for it" 'n\r'); passes installed_plugin
  local there="$HOME/.local/share/heel"
  # The latest one already: then there is nothing to ask.
  answers=(); passes installed_plugin; lacks "Update it?"
  "$real_git" -C "$HEEL_REPO" tag v0.2.0; echo v0.2.0 >"$T/latest"
  answers=("Update it? [Y/n]" 'n\r'); passes installed_plugin
  has "Heel 0.1.0 is here already, in ~/.local/share/heel, and 0.2.0 is out"; has "It stays at its version. To update it later: heel update"
  equals "$("$(bin)/heel" --version)" "Heel 0.1.0"
  (cd "$T/plugin" && passes python3 -I "$root/tests/terminal.py" --none -- bash get.sh --plugin) || exit 1
  equals "$("$(bin)/heel" --version)" "Heel 0.1.0"
  answers=("Update it? [Y/n]" '\r'); passes installed_plugin; has "Heel 0.2.0"; has "Ready."
  equals "$("$(bin)/heel" --version)" "Heel 0.2.0"
  # Nor one with something of the user's in it, or on main.
  "$real_git" -C "$HEEL_REPO" tag v0.3.0; echo v0.3.0 >"$T/latest"; answers=()
  echo mine >"$there/get.sh"; passes installed_plugin; lacks "Update it?"; equals "$(cat "$there/get.sh")" mine
  "$real_git" -C "$there" checkout -q -f main; passes installed_plugin; lacks "Update it?"
}

as_a_plugin_it_asks_before_it_gets_a_tool() {
  machine git jq herdr claude; homebrew; used_before
  answers=("Go ahead?" 'n\r'); exits 1 installed_plugin
  has "get gh, with Homebrew"; has "Nothing was changed."; [[ ! -e $HOME/.local/share/heel ]] || fail "it went on after a no"
  yes_to_all; passes installed_plugin; all_there; has "    type heel open"
}

as_a_plugin_without_a_terminal_it_goes_on() {
  machine git jq herdr gh claude; used_before
  cd "$T/plugin" || exit 1
  passes python3 -I "$root/tests/terminal.py" --none -- bash get.sh --plugin
  all_there; has "    type heel open"
}

# herdr's own question was only about Heel. herdr shows this, as the install then fails.
as_a_plugin_without_a_terminal_it_gets_no_tool() {
  machine git jq herdr claude; homebrew; used_before; local before; before=$(snapshot)
  cd "$T/plugin" || exit 1
  exits 1 python3 -I "$root/tests/terminal.py" --none -- bash get.sh --plugin
  has "get gh, with Homebrew"; has "There is no terminal to ask you in, so nothing was changed"; unchanged
}

what_cant_work_is_said_first() {
  machine git jq herdr gh claude; local before; before=$(snapshot)
  CLAUDE_CONFIG_DIR="$HOME/elsewhere" exits 1 piped; has "Heel only works with ~/.claude"; unchanged
  CLAUDE_CONFIG_DIR="$HOME/.claude/" passes piped --dry-run; unchanged
  rm "$T/bin/curl"; exits 1 piped; has "curl is missing"; unchanged
}

# Its list goes into the file. They still see it before they're asked.
with_its_output_in_a_file_the_list_is_shown() {
  machine git jq herdr gh claude
  answers=("put Heel 0.1.0 in" "" "Go ahead?" 'n\r')
  exits 1 python3 -I "$root/tests/terminal.py" "${answers[@]}" -- bash -c 'cat "$1" | bash >"$2"' _ "$root/get.sh" "$T/log"
}

main_instead_of_the_release() {
  machine git jq herdr gh claude; yes_to_all
  passes piped --main; has "put Heel from main in"
  equals "$("$real_git" -C "$HOME/.local/share/heel" symbolic-ref --short HEAD)" main
}

# As a herdr plugin would: no terminal, no questions, and Heel in a folder of its own choosing.
from_the_folder_it_is_in() {
  machine git jq herdr gh claude; copy_checkout "$T/plugins/heel"
  local get="$T/plugins/heel/get.sh" before; before=$(snapshot)
  exits 1 python3 -I "$root/tests/terminal.py" --none -- "$get" --here; unchanged
  passes without_terminal_at "$T/plugins/heel" --here --dry-run; has "Only a look"; unchanged
  [[ ! -e $T/plugins/heel/dashboard/bin ]] || fail "a look got the program into that folder"
  passes python3 -I "$root/tests/terminal.py" --none -- "$get" --here --yes
  equals "$(readlink "$(bin)/heel")" "$T/plugins/heel/bin/heel"
  [[ -e $HOME/.claude/hooks/herdr ]] || fail "herdr's hook isn't there"
  has "with a line in ~/.zshrc"; lacks "put Heel"
  not_called "git clone"; [[ ! -e $HOME/.local/share/heel ]] || fail "it got another one"
  before=$(snapshot)
  passes python3 -I "$root/tests/terminal.py" --none -- "$get" --here --yes; has "Everything is there"; unchanged
  # Piped, there is no such folder, wherever it runs.
  cd "$T/plugins/heel" || exit 1
  exits 1 without_terminal --here --yes; has "--here is for the get.sh in a folder"; unchanged
}

the_folder_it_is_in_takes_nothing_over() {
  machine git jq herdr gh claude; clone_at "$T/mine/heel"; copy_checkout "$T/plugin"
  local before; before=$(snapshot)
  exits 1 "$T/plugin/get.sh" --here --yes
  has "Heel is in $T/mine/heel already"; has "$T/plugin/install.sh --main"; unchanged
}

if [[ $# -gt 0 ]]; then for name in "$@"; do check "$name"; done; finish; fi
check from_nothing_with_homebrew
check from_nothing_without_homebrew
check only_what_is_missing_is_got
check a_look_gets_no_program
check no_changes_nothing
check what_was_typed_before_the_question_is_no_answer
check without_a_terminal_it_needs_yes
check without_a_network_nothing_changes
check a_download_that_breaks_off_runs_nothing
check a_wrong_checksum_is_not_installed
check only_a_whole_program_that_knows_the_word_is_run
check what_is_published_wrong_is_said_so
check where_nothing_runs_in_the_temporary_folder_it_goes_on
check a_folder_for_temporary_files_without_its_whole_path_is_emptied_too
check it_goes_on_where_it_was_stopped
check stopped_while_cloning_nothing_half_is_left
check stopped_while_it_looks_it_says_only_that
check stopped_in_any_way_it_leaves_nothing_temporary
check stopped_while_it_updates_it_asks_nothing_more
check killed_it_ends_with_all_it_started
check an_install_that_is_there_stays_as_it_is
check one_in_use_from_another_home_keeps_its_version
check one_from_before_0_4_0_is_said_to_need_an_update
check something_else_in_its_place_is_left_alone
check git_that_only_the_system_can_install_is_named
check git_on_a_mac_comes_from_apple
check without_apples_tools_its_git_is_never_asked
check with_sudo_it_stops
check a_home_outside_the_tests_is_refused
check piped_into_another_shell_it_says_so
check each_shell_gets_the_line_in_its_own_file
check without_a_shell_in_the_environment_it_finds_it
check without_a_home_it_stops
check what_is_in_no_encoding_stays_as_it_is
check the_line_is_added_once_and_to_the_file_itself
check herdrs_own_config_is_left_alone
check files_that_were_moved_out_of_the_way_are_named
check in_a_project_it_names_that_one
check a_shell_file_that_cant_be_written_ends_well
check a_home_with_a_space_and_git_settings_of_ones_own
check an_old_herdr_is_said_so
check with_a_yes_there_is_a_key
check as_a_plugin_it_only_asks_about_the_key
check a_newer_version_is_mentioned
check as_a_plugin_it_updates_nothing_without_a_yes
check as_a_plugin_it_asks_before_it_gets_a_tool
check as_a_plugin_without_a_terminal_it_goes_on
check as_a_plugin_without_a_terminal_it_gets_no_tool
check what_cant_work_is_said_first
check with_its_output_in_a_file_the_list_is_shown
check main_instead_of_the_release
check from_the_folder_it_is_in
check the_folder_it_is_in_takes_nothing_over
finish
