#!/usr/bin/env bash
# Bring co-herdr's own files to where bin/installed.sh says they belong, and leave links where they
# were. install.sh runs this each time, and with all in place it does nothing.
#
#   move.sh [--dry-run]
#
#   ~/.claude/co-herdr     -> ~/.config/co-herdr          what the user may read, edit and keep in a repo
#   ~/.claude/herdr-coord  -> the same                    its name until December 2026
#   its state/             -> ~/.local/state/co-herdr     locks, logs and numbers of this machine alone:
#                                                         no use in a repo or on another machine
#
# The old places stay as links, so all that goes by them works on: sessions that run, their status lines
# and hooks, an older co-herdr, and a script of the user's that links files of their own there.
#
# Nothing here deletes a file of the user's. A folder is renamed, in one step, so that whoever has a
# file open in it keeps it. Where that can't be, as the new folder is there already, what it lacks is copied
# into it, and the old one is kept in backup/. A link stays a link, and what it leads to isn't touched.
# Stopped halfway, the next run goes on from there.
set -euo pipefail
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/installed.sh"

dry=false
case $#:${1:-} in 0:) ;; 1:--dry-run) dry=true ;; *) echo "usage: move.sh [--dry-run]" >&2; exit 2 ;; esac
stay() { echo "note     $*, so your settings stay where they are for now, and work all the same" >&2; exit 1; }
there() { [[ -e $1 || -L $1 ]]; }
is_folder() { [[ -d $1 && ! -L $1 ]]; }

# One at a time. The lock names its process, so one that was killed doesn't count.
lock="$HOME/.claude/co-herdr.moving" locked=false places=()
finish() {
  # Wherever the folders with the settings' lock are by now.
  for at in ${places[@]+"${places[@]}"}; do
    [[ $(readlink "$at/settings.lock" 2>/dev/null) != "$$" ]] || rm -f "$at/settings.lock"
  done
  ! $locked || rm -f "$lock"
}
trap finish EXIT
trap 'exit 1' INT TERM HUP
# take <lock> <seconds>: fails if another live process keeps it for that long.
take() {
  local owner tries=0
  until ln -s "$$" "$1" 2>/dev/null; do
    owner=$(readlink "$1" 2>/dev/null || true)
    if [[ -n $owner ]] && ! kill -0 "$owner" 2>/dev/null; then rm -f "$1"; fi
    (( ++tries < $2 * 10 )) || return 1
    sleep 0.1
  done
}

# hold <state folder>: the settings' lock there, which every version of settings.sh takes. So nobody writes settings by
# that folder meanwhile, and who just does is done first.
hold() {
  [[ $(readlink "$1/settings.lock" 2>/dev/null) != "$$" ]] || return 0
  mkdir -p "$1"
  take "$1/settings.lock" 15 || stay "another session is changing them"
  places+=("$1")
}

# same <a> <b>: whether nothing is lost without <a>: a link to what <b> is or leads to, or the same content.
same() {
  if [[ -L $1 ]]; then [[ $1 -ef $2 || $(readlink "$1") == "$(readlink "$2" 2>/dev/null)" ]]
  else [[ -f $1 && -f $2 ]] && cmp -s "$1" "$2"; fi
}
# add <from> <to>: copies what <to> lacks of a folder, each file at once. A file that is in both and differs is
# the new place's, and is named in $differ. The role's link comes last: with it, the new place is in use.
add() {
  local item name
  mkdir -p "$2"
  for item in "$1"/* "$1"/.[!.]* "$1/coordinator.md"; do
    there "$item" || continue
    name=${item##*/}
    [[ $name != settings.lock && $name != *.new-* ]] || continue
    if [[ $name == coordinator.md && $last != true ]]; then last=true; continue; fi
    if ! there "$2/$name"; then
      rm -rf "$2/$name.new-moved"  # of a run that was stopped
      cp -RPp "$item" "$2/$name.new-moved"
      mv "$2/$name.new-moved" "$2/$name"
    elif is_folder "$item" && is_folder "$2/$name"; then add "$item" "$2/$name"
    elif ! same "$item" "$2/$name"; then differ+=("$item"); fi
  done
}
# whole_links <folder> <original>: makes the relative links in that folder absolute, to where they lead from the
# original, which can be the same folder.
whole_links() {
  local item to at
  while IFS= read -r item; do
    to=$(readlink "$item") at="$2${item#"$1"}"
    [[ $to != /* && -e $at ]] || continue
    to="$(cd -P "$(dirname "$at")/$(dirname "$to")" && pwd)/$(basename "$to")"
    # The new one first: stopped in between, none may be missing.
    rm -f "$item.new-moved" && ln -s "$to" "$item.new-moved" && rm "$item" && mv "$item.new-moved" "$item"
  done < <(find "$1" -type l ! -name '*.new-*')
}
# as_deep <old> <new>: whether a relative link leads to the same from both.
as_deep() { [[ $(cd -P "$1/../.." && pwd) == "$(cd -P "$(dirname "$2")/.." && pwd)" ]]; }
# renames <folder> <folder>: whether what is in one can be renamed into the other, and not only copied.
renames() {
  local probe=.co-herdr-probe ok=1
  rm -f "$1/$probe" "$2/$probe"  # of a run that was stopped
  : >"$1/$probe"
  if ln "$1/$probe" "$2/$probe" 2>/dev/null; then ok=0; fi
  rm -f "$2/$probe" "$1/$probe"
  return $ok
}
# swap <folder> <to> <link>: renames it, and leaves a link to <link> in its place. With perl in one go, as whoever
# looks there in between finds nothing.
swap() {
  # shellcheck disable=SC2016  # perl's
  if perl -e 'rename($ARGV[0], $ARGV[1]) or exit 1; symlink($ARGV[2], $ARGV[0]); exit 0' "$@" 2>/dev/null; then return; fi
  mv "$1" "$2"
  ln -s "$3" "$1" 2>/dev/null || true
}
# keep <folder> <new place>: puts it in backup/ there, under a name that is free.
keep() {
  local n=1 to="$2/backup/from-${1##*/}"
  mkdir -p "$2/backup"
  kept=$to
  while there "$kept"; do n=$((n + 1)); kept="$to.$n"; done
  swap "$1" "$kept" "$2"
  rm -f "$kept/settings.lock" "$kept/state/settings.lock"  # whoever has it finds the new one from now on
}
# settle <old> <new>: the folder <old> at <new>, and a link to that in its place. Whoever writes at the old
# place right in between makes a new folder there: then it goes round again.
settle() {
  local old=$1 new=$2 item differ kept last tries=0
  mkdir -p "$(dirname "$new")" 2>/dev/null || stay "can't write in $(dirname "$new")"
  [[ -w $(dirname "$new") && -w $(dirname "$old") ]] || stay "can't write in $(dirname "$new") or $(dirname "$old")"
  while :; do
    if [[ -L $old ]] && ! there "$new"; then
      # The whole folder is a link to one of the user's: that link moves.
      item=$(readlink "$old")
      [[ $item == /* ]] || item=$(cd -P "$old" && pwd)
      ln -s "$item" "$new" && rm "$old"
      echo "moved    $old to $new, a link to $item as before"
    elif is_folder "$old"; then
      # From the last round: a link made in a folder that was just back, and not in its place.
      [[ ! -L $old/${new##*/} || ! $old/${new##*/} -ef $new ]] || rm "$old/${new##*/}"
      rmdir "$new" 2>/dev/null || true
      if ! there "$new" && renames "$(dirname "$old")" "$(dirname "$new")"; then
        as_deep "$old" "$new" || whole_links "$old" "$old"
        places+=("$new" "$new/state")
        swap "$old" "$new" "$new"
        echo "moved    $old to $new"
      else
        differ=() last=false
        if [[ ${old##*/} == state ]]; then hold "$old"; else hold "$old/state"; fi
        as_deep "$old" "$new" || whole_links "$old" "$old"
        add "$old" "$new"
        # Links that the new place has too are all that a script of the user's makes: not worth a copy.
        for item in "$old"/*; do [[ ! -L $item ]] || ! same "$item" "$new/${item##*/}" || rm "$item"; done
        # Only our lock is left, in a folder that hold made for it.
        if [[ -z $(find "$old" ! -path "$old" ! -path "$old/state" ! -path "$old/state/settings.lock") && $(readlink "$old/state/settings.lock") == "$$" ]]; then
          rm "$old/state/settings.lock"; rmdir "$old/state"
        fi
        if ! rmdir "$old" 2>/dev/null; then
          keep "$old" "$new"
          # And what came in after its folder was copied. Nobody finds the way there any more.
          item=${#differ[@]} last=false
          add "$kept" "$new"
          differ=(${differ[@]+"${differ[@]:0:$item}"})
          echo "moved    what $new lacked from $old, which is in $kept now"
          for item in ${differ[@]+"${differ[@]}"}; do echo "note     both had ${item#"$old"/}, and differed: the one in $new counts, the other is in $kept"; done
        fi
      fi
    fi
    if ! there "$old"; then ln -s "$new" "$old" 2>/dev/null || true; fi
    if [[ -L $old && $old -ef $new ]]; then return 0; fi
    (( ++tries < 20 )) || stay "$old keeps coming back"
  done
}

# What there is to do: a real folder at an old place, or a link there that isn't ours.
from="" todo=()
for place in "$old_data" "$older_data"; do
  if is_folder "$place"; then todo+=("$place"); [[ -n $from ]] || from=$place; fi
done
if [[ -L $old_data && -d $old_data && ! $old_data -ef $new_data ]]; then
  # Moved before, with another XDG_CONFIG_HOME: it stays there. Any other link is the user's own folder.
  if [[ $(readlink "$old_data") == */co-herdr && -L $old_data/coordinator.md && -L $old_data/state ]]; then new_data=$(readlink "$old_data")
  elif ! there "$new_data"; then todo+=("$old_data")
  else
    echo "note     $old_data is a link to $(readlink "$old_data"), and that is what counts, not $new_data: remove one of the two" >&2
    exit 0
  fi
fi
splits() { is_folder "$new_data" && ! [[ -L $new_data/state && -d $new_data/state ]]; }
if [[ ${#todo[@]} -eq 0 && -L $old_data && $old_data -ef $new_data ]] && ! splits; then exit 0; fi
if $dry; then
  for place in ${todo[@]+"${todo[@]}"}; do echo "would move $place to $new_data, and leave a link to it there"; done
  if [[ ${#todo[@]} -eq 0 && ! -L $old_data ]]; then echo "would link $old_data -> $new_data, for what still goes by its old place"; fi
  if is_folder "$new_data/state" || is_folder "${from:-/nowhere}/state"; then echo "would move its state/ to $new_state, and leave a link to it there"; fi
  exit 0
fi

keep_in "$new_data" && keep_in "$new_state" || exit 1
mkdir -p "$HOME/.claude"
take "$lock" 60 || stay "another install has been moving them for a minute"
locked=true
# Nobody writes settings meanwhile, an older version neither: they all take this lock.
for place in "$old_data/state" "$older_data/state" "$new_data/state"; do [[ ! -d $place ]] || hold "$place"; done
places+=("$new_state")
# A copy first, once: of the settings as they were, links as links.
if [[ -n $from && ! -e $from/backup/before-move ]] && ! there "$new_data"; then
  copy="$from/backup/before-move.new-copy"
  rm -rf "$copy"  # of a run that was stopped
  mkdir -p "$copy" || stay "can't write in $from"
  for item in settings.md projects; do
    ! there "$from/$item" || cp -RPp "$from/$item" "$copy/$item" || stay "couldn't make a copy of $from/$item"
  done
  whole_links "$copy" "$from"
  mv "$copy" "$from/backup/before-move"
fi
for place in "$old_data" "$older_data"; do
  if [[ $place == "$older_data" ]] && ! there "$place"; then continue; fi
  if [[ -L $place && ! -e $place ]]; then rm "$place"; fi  # a link of ours that leads nowhere
  # On a new machine there is nothing yet. The link is there all the same: a script of the user's may come later.
  there "$place" || mkdir -p "$new_data"
  settle "$place" "$new_data"
done
if splits; then
  if [[ -L $new_data/state ]]; then rm "$new_data/state"; fi  # to where it was on another machine
  is_folder "$new_data/state" || mkdir -p "$new_state"
  settle "$new_data/state" "$new_state"
fi
