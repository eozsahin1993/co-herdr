#!/usr/bin/env bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Until January 2027 Heel was co-herdr, with the command coh, /coh and skills called coh-*, and until December 2026
# herdr-coord, with the command coordinator. This keeps those names working for who has them: in sessions that are open, in
# links, folders and herdr's config, and in people's fingers. A new install gets none of them.
#
# All that knows an old name is here. The rest asks this, or is a link to it: bin/coh, bin/coordinator and the scripts in
# skills/coh*. To let the old names go, delete those, this file and tests/test-old-names.sh, and what uses what is
# set here. get.sh has a short list of its own, as it comes alone, and docs/commands.md a section.
#
# Sourced, it sets what is below. Run, by one of those links, it runs what the old name stands for.

# Where the settings were. Both are links to where they are now, as bin/move.sh leaves them.
old_data="${HOME%/}/.claude/co-herdr" older_data="${HOME%/}/.claude/herdr-coord"
old_link_pattern='^((/var)?/home/[^/]+|/Users/[^/]+|/root)/(\.config/heel|\.claude/co-herdr)$'  # also in another machine's home
old_clone="${HOME%/}/.local/share/co-herdr"  # where get.sh put it, and where it stays
old_commands=(coh coordinator)               # in ~/.local/bin, and in bin/ here
old_kept=.before-co-herdr                    # after the name of a file of the user's that was in the way of an install
old_program=coh-panes                        # dashboard/bin/coh-panes-<key>, which a pane may still run
old_label=co-herdr-review                    # the source of a review's label in herdr
old_themes=co-herdr-                         # themes/co-herdr-<color>.json, and Claude Code's name for one: custom:co-herdr-<color>
old_lock=herdr-coord-sweep                   # in a repo's .git. A loop from before must see the lock of a new one, too
# old_one_works <command>: which of the old names that one's user types.
old_one_works() { echo "$1 goes on working$([[ $1 != coh ]] || echo ", and so does /coh")"; }
# is_old_name <name>: of a skill or a theme in here, which is there only for who has it already.
is_old_name() { [[ $1 == coh || $1 == coh-* || $1 == "$old_themes"* ]]; }
# is_our_theme <file>: a link that install.sh made to one of those, into a clone or to where one was, or the one file that the
# panes' program wrote itself. A theme of the user's can have such a name too.
is_our_theme() {
  local to
  if [[ -L $1 ]]; then
    to=$(readlink "$1")
    [[ $to == */themes/"${1##*/}" && -L ${BASH_SOURCE[0]%/*}/../themes/${1##*/} ]] && [[ ! -e $1 || -e ${to%/themes/*}/roles/coordinator.md ]]
  else [[ ${1##*/} == "${old_themes}theme.json" && -f $1 ]] && grep -F '"co-herdr, as herdr' "$1" >/dev/null; fi
}
# has_old_theme: whether a session that is open, or the user's own settings, name one of those themes: without its file,
# Claude Code forgets the color of the messages. In doubt they do.
has_old_theme() {
  local open file
  if [[ $(cat "$HOME/.claude/settings.json" "$HOME/.claude.json" 2>/dev/null) == *"custom:$old_themes"* ]]; then return 0; fi
  open=$(ps -axww -o command= 2>/dev/null) && [[ -n $open ]] || return 0
  if [[ $open == *"custom:$old_themes"* ]]; then return 0; fi
  # A lead or a worker has it in the file that it was started with. By bytes, as a Mac's sed stops at one that is no text, in
  # the command of any program.
  while IFS= read -r file; do
    if [[ ! -r $file ]] || grep -F "custom:$old_themes" "$file" >/dev/null; then return 0; fi
  done < <(LC_ALL=C sed -n 's|.* --settings \(/.*\.settings\.json\).*|\1|p' <<<"$open")
  return 1
}
# bring_in: a script of the user's from before can link their files at an old place on a new machine, after the install. Then
# that is a folder of its own, and what is linked in it counts, once it's in the right one.
bring_in() {
  local place
  for place in "$old_data" "$older_data"; do
    if [[ -d $place && ! -L $place && ! $place -ef $data ]]; then "${BASH_SOURCE[0]%/*}/move.sh" >/dev/null 2>&1 || true; return; fi
  done
}
# old_words <text>: what we put in herdr's config, as it was before.
old_words() { sed -e 's/added by Heel\.$/added by co-herdr./' -e 's/^# Heel: /# co-herdr: /' -e 's|/bin/heel bar"|/bin/coh bar"|' <<<"$1"; }

# new_words <title of a pull request>: as release notes say it now. "coh" is only a word of its own there.
new_words() { sed -E -e 's/co-herdr/Heel/g' -e 's/(^|[^[:alnum:]-])coh([^[:alnum:]]|$)/\1heel\2/g' -e 's/(^|[^[:alnum:]-])coh([^[:alnum:]]|$)/\1heel\2/g' <<<"$1"; }

# A session keeps the variables that it began with, and so does a worker's tab. Where both are set, the new one counts.
for old_name in ${!COH_@} ${!HERDR_COORD_@}; do
  new_name=${old_name#COH_} new_name=HEEL_${new_name#HERDR_COORD_}
  [[ $old_name != HERDR_COORD_HELPER ]] || new_name=HEEL_WORKER
  [[ -n ${!new_name+set} ]] || export "$new_name=${!old_name}"
done
unset old_name new_name
[[ ${BASH_SOURCE[0]} == "$0" ]] || return 0

# --- Run by an old name ---
set -euo pipefail
name=${0##*/} at=$(cd "$(dirname "$0")" && pwd) self=$0
# Not by readlink -f, which an older macOS doesn't have: the hooks of an open session come through here.
while bin=$(cd -P "$(dirname "$self")" && pwd); [[ -L $self ]]; do
  self=$(readlink "$self"); [[ $self == /* ]] || self=$bin/$self
done

# once <name>: whether this is the first time that the new one is said for it here. If that can't be kept, it isn't said.
once() {
  # shellcheck source=bin/installed.sh
  source "$bin/installed.sh" 2>/dev/null
  [[ ! -e $data/state/said-heel-$1 ]] && : 2>/dev/null >"$data/state/said-heel-$1"
}

case ${at##*/}/$name in
  coh/heel.sh)  # /coh in Claude: what /heel says, for the folder it runs in. Only the user's words aren't in it
    if once skill; then echo "At the end, add one line: /coh is called /heel now, and /coh goes on working."; echo; fi
    awk 'n > 1; /^---$/ { n++ }' "$bin/../skills/heel/SKILL.md" \
      | sed -e "s|\"\$ARGUMENTS\"|above|" -e "s|\${CLAUDE_SKILL_DIR}|${at//|/\\|}|g" ;;
  coh/*|coh-*/*)
    case $name in start-helper.sh) name=start-worker.sh ;; wait-worker.sh) name=wait-agent.sh ;; esac
    skill=${at##*/}
    exec "$bin/../skills/heel${skill#coh}/$name" "$@" ;;
  *)
    # Only to someone who types it, and not in a pane that shows something else at once.
    case ${1:-} in bar|open|report|resume|usage) ;; *)
      if [[ -t 1 && -t 2 ]] && once "$name"; then echo "$name is called heel now, and $name goes on working." >&2; fi ;;
    esac
    exec "$bin/heel" "$@" ;;
esac
