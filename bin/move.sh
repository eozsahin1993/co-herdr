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
#
# All that renames or removes goes through rename, replace, remove, remove_empty and swap below. They check each
# path right before, and none of them removes a folder with something in it.
set -euo pipefail
[[ ${HOME:-} == /?* ]] || { echo "move.sh: HOME is no full path, so nothing was moved" >&2; exit 1; }
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/installed.sh"

dry=false
case $#:${1:-} in 0:) ;; 1:--dry-run) dry=true ;; *) echo "usage: move.sh [--dry-run]" >&2; exit 2 ;; esac
stay() { echo "note     $*, so your settings stay where they are for now, and work all the same" >&2; exit 1; }
there() { [[ -e $1 || -L $1 ]]; }
is_folder() { [[ -d $1 && ! -L $1 ]]; }

# --- Renaming and removing ---

# ours <path>: ends it all unless that is a full path of co-herdr's: one of its places, something in one, or
# the lock or the probe beside one.
ours() {
  local place
  if [[ $1 == /?* && $1/ != */../* && $1/ != */./* && $1 != *//* ]]; then
    for place in "$old_data" "$older_data" "$new_data" "$new_state"; do
      [[ $place == /?*/?* ]] || continue
      case $1 in "$place"|"$place"/?*|"$place.moving"|"$place.probe") return 0 ;; esac
    done
  fi
  echo "move.sh: \"$1\" isn't co-herdr's, so it was left alone. Please report this" >&2
  exit 1
}
# remove <file or link>: never a folder. It may be gone already.
remove() { ours "$1"; if is_folder "$1"; then stay "$1 is a folder"; fi; rm -f "$1"; }
remove_empty() { ours "$1"; rmdir "$1" 2>/dev/null; }
# rename <from> <to>: never into a folder that is there.
rename() { ours "$1"; ours "$2"; if [[ -d $2 ]]; then stay "$2 is there already"; fi; mv "$1" "$2"; }
# replace <new> <file or link>: puts the one in place of the other. With perl in one go, as mv would put it into the
# folder that a link leads to.
replace() {
  ours "$1"; ours "$2"
  if is_folder "$2"; then stay "$2 is a folder"; fi
  # shellcheck disable=SC2016  # perl's
  if perl -e 'rename($ARGV[0], $ARGV[1]) or exit 1' "$1" "$2" 2>/dev/null; then return; fi
  if [[ -L $2 ]]; then remove "$2"; fi
  rename "$1" "$2"
}
# swap <folder> <to> <link>: renames it, and leaves a link to <link> in its place. With perl in one go, as
# whoever looks there in between finds nothing.
swap() {
  ours "$1"; ours "$2"
  if there "$2"; then stay "$2 is there already"; fi
  # shellcheck disable=SC2016  # perl's
  if perl -e 'rename($ARGV[0], $ARGV[1]) or exit 1; symlink($ARGV[2], $ARGV[0]); exit 0' "$@" 2>/dev/null; then return; fi
  rename "$1" "$2"
  there "$1" || ln -s "$3" "$1" 2>/dev/null || true
}

# --- Locks ---

# One at a time. The lock names its process, so one that was killed doesn't count.
lock="$old_data.moving" locked=false places=()
finish() {
  # Wherever the folders with the settings' lock are by now.
  for at in ${places[@]+"${places[@]}"}; do
    [[ $(readlink "$at/settings.lock" 2>/dev/null) != "$$" ]] || remove "$at/settings.lock"
  done
  ! $locked || remove "$lock"
}
trap finish EXIT
trap 'exit 1' INT TERM HUP
# take <lock> <seconds>: fails if another live process keeps it for that long.
take() {
  local owner tries=0
  until ln -s "$$" "$1" 2>/dev/null; do
    owner=$(readlink "$1" 2>/dev/null || true)
    if [[ -n $owner ]] && ! kill -0 "$owner" 2>/dev/null; then remove "$1"; fi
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

# --- Copying ---

# same <a> <b>: whether nothing is lost without <a>: a link to what <b> is or leads to, or the same content.
same() {
  if [[ -L $1 ]]; then [[ $1 -ef $2 || $(readlink "$1") == "$(readlink "$2" 2>/dev/null)" ]]
  else [[ -f $1 && -f $2 ]] && cmp -s "$1" "$2"; fi
}
# copy <file or link> <to>: all at once, in place of the one there. A link as a link.
copy() {
  local half="$2.new-moved"
  remove "$half"  # of a run that was stopped
  if [[ -L $1 ]]; then ln -s "$(readlink "$1")" "$half"
  elif [[ -f $1 ]]; then cp -p "$1" "$half"
  else return 0; fi  # no file, such as a socket
  replace "$half" "$2"
}
# add <from> <to>: copies what <to> lacks of a folder. A file that is in both and differs is the new place's, and is
# named in $differ, or with $over it's copied too. All but $role, and nothing half done of a settings.sh.
add() {
  local item name mode
  if [[ ! -d $2 ]]; then
    ours "$2"
    mkdir -p "$2"
    mode=$(ls -ld "$1")
    chmod "u=rwx,g=$(tr -cd rwx <<<"${mode:4:3}"),o=$(tr -cd rwx <<<"${mode:7:3}")" "$2"
  fi
  for item in "$1"/* "$1"/.[!.]*; do
    name=${item##*/}
    if ! there "$item" || [[ $item == "$role" || $name == settings.lock || $name == *.new-* ]]; then continue; fi
    # An empty folder is no reason to leave out a link of the user's.
    if [[ -L $item ]] && is_folder "$2/$name"; then remove_empty "$2/$name" || true; fi
    if is_folder "$item" && { is_folder "$2/$name" || ! there "$2/$name"; }; then add "$item" "$2/$name"
    elif ! there "$2/$name"; then copy "$item" "$2/$name"
    elif same "$item" "$2/$name"; then continue
    elif $over && ! is_folder "$item" && ! is_folder "$2/$name"; then copy "$item" "$2/$name"
    else differ+=("$item"); fi
  done
}
# whole_links <folder> <original>: makes the relative links in that folder absolute, to where they lead from the
# original, which can be the same folder.
whole_links() {
  local item to at
  # Of a run that was stopped: the old link may be gone already.
  while IFS= read -r item; do
    if there "${item%.new-moved}"; then remove "$item"; else rename "$item" "${item%.new-moved}"; fi
  done < <(find "$1" -type l -name '*.new-moved')
  while IFS= read -r item; do
    to=$(readlink "$item") at="$2${item#"$1"}"
    [[ $to != /* && -e $at ]] || continue
    to="$(cd -P "$(dirname "$at")/$(dirname "$to")" && pwd)/$(basename "$to")"
    ln -s "$to" "$item.new-moved"
    replace "$item.new-moved" "$item"
  done < <(find "$1" -type l ! -name '*.new-*' ! -name settings.lock)
}
# as_deep <old> <new>: whether a relative link leads to the same from both.
as_deep() { [[ $(cd -P "$1/../.." && pwd) == "$(cd -P "$(dirname "$2")/.." && pwd)" ]]; }

# --- Moving ---

# renames <old> <new>: whether the one can be renamed to the other, and not only copied.
renames() {
  local ok=1
  remove "$1.probe"; remove "$2.probe"  # of a run that was stopped
  : >"$1.probe"
  if ln "$1.probe" "$2.probe" 2>/dev/null; then ok=0; fi
  remove "$2.probe"; remove "$1.probe"
  return $ok
}
# keep <folder> <new place>: puts it in backup/ there, under a name that is free, and leaves a link to the new place.
keep() {
  local n=1 to="$2/backup/from-${1##*/}"
  mkdir -p "$2/backup"
  kept=$to
  while there "$kept"; do n=$((n + 1)); kept="$to.$n"; done
  swap "$1" "$kept" "$2"
  # Whoever has the lock finds the new one from now on.
  remove "$kept/settings.lock"
  if [[ -d $kept/state ]]; then remove "$kept/state/settings.lock"; fi
}
# only_our_lock <folder>: whether nothing else is in it, not even in a state/ that hold made for it.
only_our_lock() {
  [[ -z $(find "$1" ! -path "$1" ! -path "$1/state" ! -path "$1/state/settings.lock") && $(readlink "$1/state/settings.lock") == "$$" ]]
}
# settle <old> <new>: the folder <old> at <new>, and a link to that in its place. Whoever writes at the old
# place right in between makes a new folder there: then it goes round again.
settle() {
  local old=$1 new=$2 item differ kept role="" over=false tries=0 count
  mkdir -p "$(dirname "$new")" 2>/dev/null || stay "can't write in $(dirname "$new")"
  [[ -w $(dirname "$new") && -w $(dirname "$old") ]] || stay "can't write in $(dirname "$new") or $(dirname "$old")"
  while :; do
    if [[ -L $old ]] && ! there "$new"; then
      # The whole folder is a link to one of the user's: that link moves.
      item=$(readlink "$old")
      [[ $item == /* ]] || item=$(cd -P "$old" && pwd)
      ln -s "$item" "$new"
      remove "$old"
      echo "moved    $old to $new, a link to $item as before"
    elif is_folder "$old"; then
      # From the last round: a link made in a folder that was just back, and not in its place.
      item="$old/${new##*/}"
      if [[ -L $item && $item -ef $new ]]; then remove "$item"; fi
      if is_folder "$new"; then remove_empty "$new" || true; fi
      as_deep "$old" "$new" || whole_links "$old" "$old"
      if ! there "$new" && renames "$old" "$new"; then
        places+=("$new" "$new/state")
        swap "$old" "$new" "$new"
        echo "moved    $old to $new"
      else
        differ=()
        if [[ ${old##*/} == state ]]; then hold "$old"; else hold "$old/state"; role="$old/coordinator.md"; fi
        add "$old" "$new"
        # The role's link comes last: with it, the new place is in use.
        if [[ -n $role ]] && there "$role" && ! there "$new/coordinator.md"; then copy "$role" "$new/coordinator.md"; fi
        # Links that the new place has too are all that a script of the user's makes: not worth a copy.
        for item in "$old"/*; do
          if [[ -L $item ]] && same "$item" "$new/${item##*/}"; then remove "$item"; fi
        done
        if only_our_lock "$old"; then remove "$old/state/settings.lock"; remove_empty "$old/state" || true; fi
        if ! remove_empty "$old"; then
          count=${#differ[@]}
          keep "$old" "$new"
          # And what came in after its folder was copied. Nobody finds the way there any more.
          role=""
          add "$kept" "$new"
          echo "moved    what $new lacked from $old, which is in $kept now"
          for item in ${differ[@]+"${differ[@]:0:$count}"}; do echo "note     both had ${item#"$old"/}, and differed: the one in $new counts, the other is in $kept"; done
        fi
      fi
    fi
    if ! there "$old"; then ln -s "$new" "$old" 2>/dev/null || true; fi
    if [[ -L $old && $old -ef $new ]]; then return 0; fi
    (( ++tries < 20 )) || stay "$old keeps coming back"
  done
}

# A script of the user's that links their folder at projects/ makes the link inside, if projects/ is there already.
is_inside() { inner="$new_data/projects/projects"; is_folder "$new_data/projects" && [[ -L $inner && -d $inner ]]; }
# take_out: puts that link in the place of projects/, unless there are settings in it that the user's folder hasn't got.
take_out() {
  local item kept to n=1
  while IFS= read -r item; do
    if same "$item" "$inner/${item#"$new_data/projects/"}"; then continue; fi
    echo "note     $new_data/projects has settings of its own, such as ${item##*/}, so your link to $(readlink "$inner") is inside it and doesn't count. Move them there, and run this again"
    return
  done < <(find "$new_data/projects" ! -type d ! -path "$inner")
  to=$(readlink "$inner") kept="$new_data/backup/from-projects"
  mkdir -p "$new_data/backup"
  while there "$kept"; do n=$((n + 1)); kept="$new_data/backup/from-projects.$n"; done
  swap "$new_data/projects" "$kept" "$to"
  remove "$kept/projects"
  remove_empty "$kept" || true
  echo "moved    your link to $to out of projects/, into its place"
}

# What there is to do: a real folder at an old place, or a link there that isn't ours.
from="" todo=()
for place in "$old_data" "$older_data"; do
  if is_folder "$place"; then todo+=("$place"); [[ -n $from ]] || from=$place; fi
done
if [[ -L $old_data && -d $old_data && ! $old_data -ef $new_data ]]; then
  # Moved before, with another XDG_CONFIG_HOME: it stays there. Any other link is the user's own folder.
  if [[ $(readlink "$old_data") == /?*/co-herdr && -L $old_data/coordinator.md && -L $old_data/state ]]; then new_data=$(readlink "$old_data")
  elif ! there "$new_data"; then todo+=("$old_data")
  else
    echo "note     $old_data is a link to $(readlink "$old_data"), and that is what counts, not $new_data: remove one of the two" >&2
    exit 0
  fi
fi
splits() { is_folder "$new_data" && ! [[ -L $new_data/state && -d $new_data/state ]]; }
if [[ ${#todo[@]} -eq 0 && -L $old_data && $old_data -ef $new_data ]] && ! splits && ! is_inside; then exit 0; fi
if $dry; then
  for place in ${todo[@]+"${todo[@]}"}; do echo "would move $place to $new_data, and leave a link to it there"; done
  if [[ ${#todo[@]} -eq 0 && ! -L $old_data ]]; then echo "would link $old_data -> $new_data, for what still goes by its old place"; fi
  if is_inside; then echo "would look whether your link in $new_data/projects can take its place"; fi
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
  half="$from/backup/before-move.new-copy" over=true role="" differ=()
  mkdir -p "$half" || stay "can't write in $from"
  for item in settings.md projects; do
    if is_folder "$from/$item"; then add "$from/$item" "$half/$item"
    elif there "$from/$item"; then copy "$from/$item" "$half/$item"; fi
  done
  whole_links "$half" "$from"
  rename "$half" "$from/backup/before-move"
fi
for place in "$old_data" "$older_data"; do
  if [[ $place == "$older_data" ]] && ! there "$place"; then continue; fi
  if [[ -L $place && ! -e $place ]]; then remove "$place"; fi  # a link of ours that leads nowhere
  # On a new machine there is nothing yet. The link is there all the same: a script of the user's may come later.
  there "$place" || mkdir -p "$new_data"
  settle "$place" "$new_data"
done
if splits; then
  if [[ -L $new_data/state ]]; then remove "$new_data/state"; fi  # to where it was on another machine
  is_folder "$new_data/state" || mkdir -p "$new_state"
  settle "$new_data/state" "$new_state"
fi
if is_inside; then take_out; fi
