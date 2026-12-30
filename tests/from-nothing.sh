#!/usr/bin/env bash
# From nothing to a coordinator that says hello, with the real downloads, the real herdr and the real
# Claude Code, in a throwaway home with a herdr of its own. Only Claude's API is a stand-in, and the
# Heel that is installed is this checkout. CI runs it on a Mac and in a clean Linux
# (.github/workflows/install.yml), and each week, as herdr and its plugins change. Then the same install once more as a
# plugin of herdr. It takes about two minutes, and leaves nothing behind.
#
#   tests/from-nothing.sh             here, with Homebrew out of sight
#   tests/from-nothing.sh --no-git    where git is missing on a Linux: it only has to say so
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
set -uo pipefail
root=$(cd -P "$(dirname "$0")/.." && pwd)
while IFS= read -r var; do unset "$var"; done < <(compgen -e | grep -E '^(HERDR_(ENV|PANE|TAB|WORK|SOCK|BIN)|CLAUDE|ANTHROPIC|GIT_|GH_|GITHUB_TOKEN)')
export PATH=/usr/bin:/bin:/usr/sbin:/sbin SHELL=/bin/bash TERMINAL_SECONDS=100 TERMINAL_PAUSE=2
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl ssh apt-get dnf yum pacman zypper apk  # those that the system has
# herdr's panes start their own shell, with what this machine puts on its PATH.
# shellcheck disable=SC2016
at=$(bash -lc 'command -v heel')
[[ -z $at || $at == "$HOME"/* ]] || { echo "FAIL  another heel is on the PATH of every shell here, at $at"; exit 1; }
work=$(mktemp -d) && [[ -n $work && -d $work ]] || exit 1
api=""
# shellcheck disable=SC2329  # the trap runs it
clean_up() {
  if [[ -n $api ]]; then kill "$api" 2>/dev/null; wait "$api" 2>/dev/null; fi
  "$HOME/.local/bin/herdr" server stop >/dev/null 2>&1
  rm -rf "$work"
  if [[ -n $throwaway && $HOME == "$throwaway" && $HOME != "$real_home" ]]; then chmod -R u+w "$throwaway"; rm -rf "$throwaway"; fi
}
trap clean_up EXIT
fail() { printf 'FAIL  %s\n' "$@"; echo "$out" | tail -n 60; exit 1; }
has() { [[ $out == *"$1"* ]] || fail "it doesn't say: $1"; }
snapshot() { (cd "$HOME" && find . | sort | cksum); }
in_terminal() { python3 -I "$root/tests/terminal.py" "$@" 2>&1; }

if [[ ${1:-} == --no-git ]]; then
  before=$(snapshot)
  out=$(bash "$root/get.sh" --yes 2>&1) && fail "it went on without git"
  has "git is missing, and only your system can install it"; has "apt-get install -y git"
  [[ $(snapshot) == "$before" ]] || fail "it changed something"
  echo "ok    without git, it says how to get it"; exit
fi

# This checkout, as the repository that get.sh clones.
mkdir "$work/source"
tar cf - -C "$root" --exclude=.git --exclude=./dashboard/bin --exclude=./dashboard/target . | tar xf - -C "$work/source"
(cd "$work/source" && git init -q . && git symbolic-ref HEAD refs/heads/main && git add -A \
  && git -c user.name=Test -c user.email=test@example.com commit -q -m Heel) || exit 1
export HEEL_REPO="$work/source"
# The program of a change that isn't on main yet is published nowhere. Then a stand-in does. It has no settings, but says what Resume is
# without one: whatever isn't a clear on brings nothing back after a restart. And of the hook it does what a coordinator needs for that,
# as dashboard/src/hook/data.rs: it tells herdr how to start this one again, and has it go on.
cat >"$work/stand-in" <<'PROGRAM'
#!/bin/sh
tell() {
  [ -n "$id" ] && [ -n "$HERDR_PANE_ID" ] && [ -n "$TURN_START" ] || return 0
  eval "set -- $(printf %s "$TURN_START" | jq -r --arg id "$id" 'map(if . == "<conversation>" then $id else . end) | @sh')"
  herdr pane report-agent-session "$HERDR_PANE_ID" --source turns --agent claude --agent-session-id "$id" -- "$@" >/dev/null 2>&1
}
case "$*" in
  "settings --start") echo "how it will work here"; read -r _ ;;
  *" get Resume") echo on ;;
  hook|"hook begun")
    input=$(cat); of() { printf %s "$input" | jq -r "$1 // empty"; }
    id=$(of .session_id)
    if [ "$*" = hook ]; then [ "$(of .hook_event_name)" != Stop ] || tell; exit 0; fi
    sleep 2
    [ "$(of .source)" = startup ] || tell
    exec "$(dirname "$0")/../../bin/heel" resume "$(printf %s "$TURN_START" | jq -r '.[2]')" --settle "${CLAUDE_PID:-0}" ;;
esac
PROGRAM
key=$(bash -c 'source "$1/dashboard/binary.sh"; echo "$program_key"' _ "$HEEL_REPO")
if ! curl -fsSLI -o /dev/null "https://github.com/eozsahin1993/herdr-heel/releases/download/panes-$key/SHA256SUMS" 2>/dev/null; then
  echo "note  the panes' program $key isn't published, so this has a stand-in for it"
  mkdir -p "$work/panes/panes-$key"; export HEEL_PANES_URL="file://$work/panes"
  (cd "$work/panes/panes-$key" && for name in macos-arm64 macos-x86_64 linux-arm64 linux-x86_64; do
    cp "$work/stand-in" "heel-$name"; sha256sum "heel-$name" 2>/dev/null || shasum -a 256 "heel-$name"
  done >SHA256SUMS)
fi
# shellcheck disable=SC2016  # that bash's own arguments
get=(bash -c 'cat "$1" | bash -s -- --main "${@:2}"' _ "$root/get.sh")

before=$(snapshot)
out=$(in_terminal --none -- "${get[@]}") && fail "without a terminal it went on"
has "There is no terminal to ask you in"
out=$(in_terminal "Go ahead?" 'n\r' -- "${get[@]}") && fail "it took n for a yes"
[[ $(snapshot) == "$before" ]] || fail "it changed something before a yes"
echo "ok    without a yes, nothing changes"

out=$(in_terminal "Go ahead?" '\r' "A key for it" '\r' -- "${get[@]}") || fail "it didn't install"
has "heel init"
for tool in claude herdr gh jq heel; do PATH="$HOME/.local/bin:$PATH" "$tool" --version >/dev/null 2>&1 || fail "$tool doesn't run"; done
out=$(SHELL=/bin/bash bash -ic 'command -v heel' 2>/dev/null; cat "$HOME"/.bash* 2>/dev/null); has ".local/bin"
has_plugin() { "$HOME/.local/bin/herdr" plugin list --json | grep '"plugin_id": *"heel"' >/dev/null; }
has_plugin || fail "herdr doesn't have the plugin"
"$HOME/.local/bin/herdr" config check >/dev/null || fail "herdr doesn't take its config with the key"
echo "ok    everything is installed, and runs"
before=$(snapshot)
out=$(in_terminal -- "${get[@]}") || fail "a second time, it failed"
has "Everything is there"
[[ $(snapshot) == "$before" ]] || fail "a second time, it changed something"
echo "ok    a second time, there is nothing to do"

# A project that Claude Code hasn't seen. Someone who has used Claude Code before, with a made-up key.
mkdir -p "$HOME/code/website"; cd "$HOME/code/website" || exit 1
git init -q . && git -c user.name=Test -c user.email=test@example.com commit -q --allow-empty -m first
export ANTHROPIC_API_KEY=sk-ant-api03-made-up-for-a-throwaway-home-0123456789abcdef
PATH="$HOME/.local/bin:$PATH" jq -n --arg key "${ANTHROPIC_API_KEY: -20}" \
  '{hasCompletedOnboarding: true, theme: "dark", customApiKeyResponses: {approved: [$key], rejected: []}}' >"$HOME/.claude.json"
python3 -I "$root/tests/stand-in-api.py" "$work/port" "Hello-from-the-coordinator" & api=$!
for _ in {1..50}; do [[ ! -s $work/port ]] || break; sleep 0.1; done
ANTHROPIC_BASE_URL="http://127.0.0.1:$(cat "$work/port")"; export ANTHROPIC_BASE_URL

# herdr's screen, with its list of spaces, comes first: what is typed before that is lost. The hello may be
# drawn there in pieces, so this asks herdr what is in the coordinator's pane.
# shellcheck disable=SC2016
hello='$ "$HOME/.local/bin/herdr" agent read website-coord | grep "Hello-from-the-coordinator"'
out=$(in_terminal Trust '\r' -- "$HOME/.local/bin/heel" init) && fail "it started in a folder that isn't trusted"
has "nothing was started"
"$HOME/.local/bin/herdr" workspace list >/dev/null 2>&1 && fail "it started herdr"
echo "ok    without trust, nothing starts"
# Yes is the second answer. Then Enter takes the settings as they are, herdr opens on the coordinator, and ctrl+b q leaves it.
out=$(in_terminal Trust '\x1b[B' "" '\r' "how it will work here" '\r' "Opening herdr" '' spaces '' "$hello" '\x02' "" q -- "$HOME/.local/bin/heel" init) || fail "no coordinator said hello"
agents() { "$HOME/.local/bin/herdr" agent list | PATH="$HOME/.local/bin:$PATH" jq -r '[.result.agents[].name] | sort | join(" ")'; }
[[ $(agents) == "website-coord website-general" ]] || fail "herdr has other agents: $(agents)"
echo "ok    from a plain terminal, the coordinator says hello"
out=$(in_terminal "Opening herdr" '' spaces '' "$hello" '\x02' "" q -- "$HOME/.local/bin/heel" init) || fail "a second time, it didn't bring the coordinator back"
[[ $(agents) == "website-coord website-general" ]] || fail "a second time, there are others: $(agents)"
echo "ok    a second time, it brings the same one back"

# herdr starts the coordinator's Claude again as its hook has told it to, and none for general, which has no conversation
# yet. The plugin sees to that one.
cat >"$work/both-are-back" <<'BACK'
#!/bin/bash
PATH="$HOME/.local/bin:$PATH"
herdr agent read website-coord | grep "herdr was restarted, so this goes on" >/dev/null || exit 1
for pane in $(herdr pane list | jq -r '.result.panes[] | select(.agent == "claude") | .pane_id'); do herdr pane process-info --pane "$pane"; done \
  | jq -es '[.[].result.process_info.foreground_processes[] | select((.argv // []) | index("--remote-control"))] | length == 2' >/dev/null
BACK
chmod +x "$work/both-are-back"
"$HOME/.local/bin/herdr" server stop >/dev/null 2>&1; sleep 1
out=$(in_terminal spaces '' "\$ $work/both-are-back" '\x02' "" q -- "$HOME/.local/bin/herdr") || {
  "$HOME/.local/bin/herdr" plugin log list --plugin heel --limit 1 | PATH="$HOME/.local/bin:$PATH" jq -r '.result.logs[] | .stdout, .stderr'
  fail "after a restart of herdr, the two sessions didn't come back"
}
# herdr knows a Claude that is still starting by no name yet, and an /exit for it would be lost.
in_herdr() { "$HOME/.local/bin/herdr" "$1" list | PATH="$HOME/.local/bin:$PATH" jq "${@:2}"; }
rest() { in_herdr agent -e '[.result.agents[] | select(.agent_status | IN("idle", "done")) | .name] | sort == ["website-coord", "website-general"]' >/dev/null; }
for _ in {1..60}; do ! rest || break; sleep 0.5; done
rest || fail "after a restart of herdr, the two sessions didn't come to rest: $(in_herdr agent -c '[.result.agents[] | {name, agent_status}]')"
left=$(in_herdr pane -r '.result.panes | group_by(.workspace_id)[] | select(any(.[]; .agent == "claude")) | .[] | select((.label // "") == "" and .agent != "claude") | .pane_id')
[[ -z $left ]] || fail "after a restart of herdr, there are panes that nobody needs: $left"
echo "ok    after a restart of herdr, both sessions come back by themselves, and leave no other pane open"

out=$("$HOME/.local/bin/heel" uninstall --yes 2>&1) && fail "it uninstalled itself under a running coordinator"
for name in website-coord website-general; do "$HOME/.local/bin/herdr" agent prompt "$name" /exit >/dev/null 2>&1; done
for _ in {1..40}; do [[ -n $(agents) ]] || break; sleep 0.5; done
out=$("$HOME/.local/bin/heel" uninstall --yes 2>&1) || fail "it didn't uninstall"
if [[ -e $HOME/.local/bin/heel || -e $HOME/.local/share/heel || -e $HOME/.claude/skills/heel ]] || has_plugin; then fail "it's still there"; fi
echo "ok    it's uninstalled"

# This checkout as the repo that herdr asks GitHub for, with the number of the latest release, as get.sh asks for that.
latest=$(curl -fsSLI -o /dev/null -w '%{url_effective}' https://github.com/eozsahin1993/herdr-heel/releases/latest) || fail "can't reach GitHub"
git -C "$work/source" tag "${latest##*/}"
git config --file "$HOME/.gitconfig" "url.$work/source.insteadOf" https://github.com/eozsahin1993/herdr-heel
git config --file "$HOME/.gitconfig" --add "url.$work/source.insteadOf" https://github.com/eozsahin1993/herdr-heel.git
out=$(in_terminal "Install this plugin?" 'y\r' "A key for it" '\r' -- "$HOME/.local/bin/herdr" plugin install eozsahin1993/herdr-heel) || fail "the plugin didn't install"
has "Ready. In herdr"; has_plugin || fail "herdr doesn't have the plugin"
[[ $(readlink "$HOME/.local/bin/heel") == "$HOME/.local/share/heel/bin/heel" ]] || fail "heel isn't where get.sh puts it"
out=$("$HOME/.local/bin/heel" --version) || fail "heel doesn't run"
echo "ok    as a plugin of herdr, it's the same install"
