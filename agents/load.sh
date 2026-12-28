# shellcheck shell=bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Sourced by every script that starts, reads or continues an agent. What is special
# about one kind of agent is in agents/<kind>.sh, and nowhere else: see README.md there.

agents_dir=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# What leads and workers run on unless the project's `Agent:` setting says otherwise.
default_agent=claude
# What coordinators and general sessions run on. Not a setting: see README.md.
coordinator_agent=claude

has_agent() { [[ $1 =~ ^[a-z][a-z0-9-]*$ && $1 != load && -r $agents_dir/$1.sh ]]; }

# use_agent <kind>: from here on, the agent_ functions and variables are that kind's.
# Fails if there is no file for it, and says which there are.
use_agent() {
  local name known=""
  if ! has_agent "$1"; then
    for name in "$agents_dir"/*.sh; do
      name=$(basename "$name" .sh)
      [[ $name == load ]] || known+="${known:+, }$name"
    done
    echo "co-herdr doesn't work with the agent $1 yet, only with: $known" >&2
    return 1
  fi
  # Nothing of the kind before may stay: a file can leave a function out.
  while IFS= read -r name; do unset -f "$name"; done < <(compgen -A function agent_)
  agent_kind=$1
  # shellcheck source=agents/claude.sh
  source "$agents_dir/$1.sh"
}

# is_word <model or effort>: whether it can be one, or nothing. A name is the agent's own and not checked here, but one that
# starts with - would be an option to it, and several words are a sentence.
is_word() { [[ -z $1 || $1 =~ ^[A-Za-z0-9][^[:space:]]*$ ]]; }

# use_agent_seen <kind>: the same for one that already runs, by the kind herdr says it
# is. herdr knows more kinds than there are files here, and a shell has none: those
# are read as the default agent.
use_agent_seen() { if has_agent "$1"; then use_agent "$1"; else use_agent "$default_agent"; fi; }
