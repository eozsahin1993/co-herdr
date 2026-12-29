#!/usr/bin/env bash
# Make the folder of Heel's own files where bin/installed.sh says it belongs. One from when Heel had another
# name is brought there, and a link stays where it was. install.sh runs this each time, and with all in place it
# does nothing.
#
#   move.sh [--dry-run]
#
#   $old_data, $older_data  -> ~/.config/heel         what the user may read, edit and keep in a repo
#   its state/              -> ~/.local/state/heel    locks, logs and numbers of this machine alone:
#                                                     no use in a repo or on another machine
#
# The old places stay as links, so all that goes by them works on: sessions that run, their status lines
# and hooks, an older Heel, and a script of the user's that links files of their own there.
#
# Nothing here deletes a file of the user's. A folder is renamed, in one step, so that whoever has a
# file open in it keeps it. Where that can't be, as the new folder is there already or on another disk, what it
# lacks is copied into it, and the old one is kept beside its place, as <name>.before-heel. A link stays a
# link, and what it leads to isn't touched. Stopped halfway, the next run goes on from there.
#
# All that renames or removes goes through rename, replace, remove, remove_empty and swap below. They check each
# path right before, and none of them removes a folder with something in it.
set -euo pipefail
[[ ${HOME:-} == /?* ]] || { echo "move.sh: HOME is no full path, so nothing was moved" >&2; exit 1; }
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/installed.sh"
unset CDPATH

dry=false
case $#:${1:-} in 0:) ;; 1:--dry-run) dry=true ;; *) echo "usage: move.sh [--dry-run]" >&2; exit 2 ;; esac
said=false
stay() { said=true; echo "note     $*, so your settings stay where they are for now, and work all the same" >&2; exit 1; }
there() { [[ -e $1 || -L $1 ]]; }
is_folder() { [[ -d $1 && ! -L $1 ]]; }

# --- Renaming and removing ---

# ours <path>: ends it all unless that is a full path of Heel's: one of its places, something in one, or
# what this makes beside one.
ours() {
  local place
  if [[ $1 == /?* && $1/ != */../* && $1/ != */./* ]]; then
    for place in "$old_data" "$older_data" "$new_data" "$new_state"; do
      [[ $place == /?*/?* ]] || continue
      case $1 in "$place"|"$place"/?*|"$place.moving"|"$place.probe"|"$place.copied"|"$place.before-heel"*|"$place$old_kept"*) return 0 ;; esac
    done
  fi
  said=true
  echo "move.sh: \"$1\" isn't Heel's, so it was left alone. Please report this" >&2
  exit 1
}
# remove <file or link>: never a folder. It may be gone already.
remove() { ours "$1"; if is_folder "$1"; then stay "$1 is a folder"; fi; rm -f "$1"; }
remove_empty() { ours "$1"; rmdir "$1" 2>/dev/null; }
# rename <from> <to>: never into a folder that is there.
rename() { ours "$1"; ours "$2"; if [[ -d $2 ]]; then stay "$2 is there already"; fi; mv "$1" "$2"; }
# replace <new> <file or link>: puts the one in place of the other. With perl in one go, as mv would put it into the
# folder that a link leads to. What perl says doesn't count here either, only whether the new one is still there.
replace() {
  ours "$1"; ours "$2"
  there "$1" || return 1
  if is_folder "$2"; then stay "$2 is a folder"; fi
  # shellcheck disable=SC2016  # perl's
  { perl -e 'rename($ARGV[0], $ARGV[1]) or exit 1' "$1" "$2" || true; } 2>/dev/null
  there "$1" || return 0
  if [[ -L $2 ]]; then remove "$2"; fi
  rename "$1" "$2"
}
# swap <folder> <to> <link>: renames it, and leaves a link to <link> in its place. Fails if it can't be renamed, as when
# it's a disk of its own. Whoever looks there in between must never find nothing. So the first way has no such moment. The
# others have one, and put_link goes on if this is stopped in it.
# What a way says of itself doesn't count, only whether that folder has arrived: a system can also kill who asks it for
# the first one, or say yes and do nothing.
swap() {
  local way status folder
  ours "$1"; ours "$2"
  if there "$2"; then stay "$2 is there already"; fi
  remove "$1.probe"; ln -s "$3" "$1.probe" 2>/dev/null || return 1
  folder=$(number_of "$1")
  for way in trade_places rename_and_link move_it; do
    status=0; "$way" "$@" || status=$?
    # Someone may have made a new one at the old place by now, or at the new one before.
    if is_folder "$2" && { ! is_folder "$1" || [[ $(number_of "$2") == "$folder" ]]; }; then put_link "$1"; return 0; fi
    if [[ -L $2 && $(readlink "$2") == "$3" ]]; then remove "$2"; fi  # the link that was to trade places
    if [[ $way == rename_and_link && $status == 1 ]]; then break; fi  # the system refuses it, so nothing else can either
  done
  remove "$1.probe"
  return 1
}
# number_of <folder>: which one it is, whatever its name.
number_of() { local number; read -r number _ < <(ls -di "$1" 2>/dev/null) || true; echo "${number:-}"; }
# trade_places <folder> <to> <link>: the link is made at <to>, and the system lets the two trade places at once: renameatx_np
# on a Mac, renameat2 on Linux, by their numbers, as perl has no name for them.
# This and the next one are silent, also when the shell would say that perl was killed.
trade_places() {
  # shellcheck disable=SC2016  # perl's
  perl -e '
    use Config;
    my ($from, $to, $link) = @ARGV;
    my %number = (darwin => 488, "linux-x86_64" => 316, "linux-aarch64" => 276);
    my $number = $number{$^O} || $number{"$^O-" . ($Config{archname} =~ /^([^-]+)/)[0]};
    exit 1 if !$number || !symlink($link, $to);
    exit 0 if syscall($number, -2, $from, -2, $to, 2) == 0;
    unlink($to);
    exit 1' "$@"
} 2>/dev/null
# rename_and_link <the same>: right after each other, in one program. Ends with 1 only if it can't be renamed.
rename_and_link() {
  # shellcheck disable=SC2016  # perl's
  perl -e 'rename($ARGV[0], $ARGV[1]) or exit 1; symlink($ARGV[2], $ARGV[0]); exit 0' "$@"
} 2>/dev/null
# move_it <the same>: where perl doesn't run. put_link makes the link. Not to another disk, where mv would copy and delete.
move_it() { [[ $(disk "$1") == "$(disk "$(dirname "$2")")" ]] && rename "$1" "$2"; }
# put_link <place>: the link that swap and settle make ready beside a place first, in that place, if nothing is there.
put_link() {
  [[ -L $1.probe ]] || return 0
  there "$1" || ln -s "$(readlink "$1.probe")" "$1" 2>/dev/null || true
  remove "$1.probe"
}
# stopped_swap <path>: whether it's what a swap leaves that was killed in there: a link to itself.
stopped_swap() { [[ -L $1 && $(readlink "$1") == "$1" ]]; }

# --- Locks ---

# One at a time. The lock names its process, so one that was killed doesn't count.
lock="$old_data.moving" locked=false places=()
finish() {
  local status=$? at
  # Wherever the folders with the settings' lock are by now.
  for at in ${places[@]+"${places[@]}"}; do
    [[ $(readlink "$at/settings.lock" 2>/dev/null) != "$$" ]] || remove "$at/settings.lock"
  done
  ! $locked || remove "$lock"
  # Such as a full disk, of which cp or mkdir has said so.
  if (( status != 0 )) && ! $said; then echo "note     your settings couldn't be moved completely: see above. They work all the same, and the next install goes on from there" >&2; fi
}
trap finish EXIT
trap 'exit 1' INT TERM HUP
# take <lock> <seconds>: fails if another live process keeps it for that long.
take() {
  local owner tries=0 took_over=false
  while :; do
    if ln -s "$$" "$1" 2>/dev/null; then
      $took_over || return 0
      # Another one may have seen the dead owner too, and take this for its lock.
      sleep 0.2
      if [[ $(readlink "$1" 2>/dev/null) == "$$" ]]; then return 0; fi
    fi
    owner=$(readlink "$1" 2>/dev/null || true)
    if [[ -n $owner ]] && ! kill -0 "$owner" 2>/dev/null; then remove "$1"; took_over=true; continue; fi
    (( ++tries < $2 * 10 )) || return 1
    sleep 0.1
  done
}
# hold <state folder>: the settings' lock there, which every version of settings.sh takes. So nobody writes settings by
# that folder meanwhile, and who just does is done first.
hold() {
  [[ $(readlink "$1/settings.lock" 2>/dev/null) != "$$" ]] || return 0
  mkdir -p "$1" 2>/dev/null || true
  [[ -w $1 ]] || stay "can't write in $1"
  take "$1/settings.lock" 15 || stay "another session is changing them"
  places+=("$1")
}

# --- Copying ---

# target <link> [<its place>]: the full path it leads to, there or not. With <its place>, from there.
target() {
  local to at dir
  to=$(readlink "$1") at=$(dirname "${2:-$1}")
  if [[ $to == /* ]]; then echo "$to"; return; fi
  if dir=$(cd -P "$at/$(dirname "$to")" 2>/dev/null && pwd); then echo "${dir%/}/$(basename "$to")"; return; fi
  dir=$(cd -P "$at" && pwd)
  while :; do
    case $to in ../*) dir=$(dirname "$dir") to=${to#../} ;; ./*) to=${to#./} ;; *) break ;; esac
  done
  echo "${dir%/}/$to"
}
# same <a> <b>: whether nothing is lost without <a>: a link to what <b> is or leads to, or the same content.
same() {
  if [[ -L $1 ]]; then [[ $1 -ef $2 || ( -L $2 && $(target "$1") == "$(target "$2")" ) ]]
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
# half_done <name>: of a copy here that was stopped, or of a settings.sh. Nothing else, as it can be a project's name.
half_done() { [[ $1 =~ \.new-(moved|copy|[0-9]+(\.old)?)$ ]]; }
# add <from> <to>: copies what <to> lacks of a folder. A file that is in both and differs is the new place's, and is
# named in $differ. But not if it's from a run that was stopped, by the list in $copied, and the old place was in use
# since, by $in_use: then it's copied again. With $over, all are. $role is left out.
add() {
  local item name to mode
  # Never through a link of the user's, into a folder of theirs.
  if [[ -L $2 && $2 != "$new_data" && $2 != "$new_data/state" ]]; then stay "$2 is a link"; fi
  if [[ ! -d $2 ]]; then
    ours "$2"
    mkdir -p "$2"
    mode=$(ls -ld "$1")
    chmod "u=rwx,g=$(tr -cd rwx <<<"${mode:4:3}"),o=$(tr -cd rwx <<<"${mode:7:3}")" "$2"
  fi
  for item in "$1"/* "$1"/.[!.]*; do
    name=${item##*/} to="$2/${item##*/}"
    if ! there "$item" || [[ $item == "$role" || $name == settings.lock ]] || half_done "$name"; then continue; fi
    # An empty folder is no reason to leave out a link of the user's.
    if [[ -L $item ]] && is_folder "$to"; then remove_empty "$to" || true; fi
    if [[ -L $to && ! -e $to && -e $item ]]; then
      echo "note     $to was a link to $(readlink "$to"), which isn't there, so the one of $1 took its place"
      remove "$to"
    fi
    # Its state/ is a link to where it belongs, once that is moved.
    if is_folder "$item" && { is_folder "$to" || ! there "$to" || [[ $to == "$new_data/state" && -d $to ]]; }; then add "$item" "$to"
    elif ! there "$to"; then
      [[ -z $copied ]] || printf '%s\n' "$to" >>"$copied"
      copy "$item" "$to"
    elif same "$item" "$to"; then continue
    elif ! is_folder "$item" && ! is_folder "$to" && { $over || { ! $in_use && grep -qxF -- "$to" "$copied" 2>/dev/null; }; }; then copy "$item" "$to"
    else differ+=("$item"); fi
  done
}
# whole_links <folder> <original>: makes the relative links in that folder that lead out of it absolute, to where they
# lead from the original, which can be the same folder.
whole_links() {
  local item to at base
  base=$(cd -P "$2" && pwd)
  # Of a run that was stopped: the old link may be gone already.
  while IFS= read -r item; do
    if there "${item%.new-moved}"; then remove "$item"; else rename "$item" "${item%.new-moved}"; fi
  done < <(find "$1" -type l -name '*.new-moved')
  while IFS= read -r item; do
    [[ $(readlink "$item") != /* ]] || continue
    at="$2${item#"$1"}"
    to=$(target "$item" "$at")
    # One that ended up inside projects/, as is_inside says, was meant from one level up.
    if [[ ! -e $to && $item == */projects/projects ]]; then to=$(target "$item" "${at%/projects}"); fi
    case $to in "$base"/*) continue ;; esac
    ln -s "$to" "$item.new-moved"
    replace "$item.new-moved" "$item"
  done < <(find "$1" -type l ! -name settings.lock)
}

# --- Moving ---

# disk <folder>
disk() { df -P "$1" 2>/dev/null | awk 'NR == 2 { print $1 }'; }
# renames <old> <new>: whether the one can be renamed to the other, and not only copied.
renames() {
  local ok=1
  [[ $(disk "$1") == "$(disk "$(dirname "$1")")" ]] || return 1
  remove "$1.probe"; remove "$2.probe"  # of a run that was stopped
  : >"$1.probe"
  if ln "$1.probe" "$2.probe" 2>/dev/null; then ok=0; fi
  remove "$2.probe"; remove "$1.probe"
  return $ok
}
# keep <folder> <link>: gives it a name that is free, beside its place, so that it's never copied to another disk.
# Leaves a link to <link>. Fails if it can't be renamed.
keep() {
  local n=1
  is_folder "$1" || return 1
  kept="$1.before-heel"
  while there "$kept"; do
    if [[ -L $kept && $(readlink "$kept") == "$2" ]]; then remove "$kept"; break; fi  # of a swap that was killed
    n=$((n + 1)); kept="$1.before-heel.$n"
  done
  if [[ -n $copied ]]; then printf 'kept: %s\n' "$kept" >>"$copied" || return 1; fi
  swap "$1" "$kept" "$2" || return 1
}
# tidy <kept folder> <new>: takes out what isn't worth keeping: links that the new place has too, which is all that a
# script of the user's makes, and then the folder itself, if it's empty.
tidy() {
  local item
  # A folder compared with itself would lose all its links.
  if ! is_folder "$1" || [[ $1 -ef $2 ]]; then return 0; fi
  # Whoever wants the lock finds the new one by now.
  remove "$1/settings.lock"
  if is_folder "$1/state"; then remove "$1/state/settings.lock"; fi
  for item in "$1"/*; do
    if [[ -L $item ]] && same "$item" "$2/${item##*/}"; then remove "$item"; fi
  done
  if is_folder "$1/state"; then remove_empty "$1/state" || true; fi
  remove_empty "$1" || true
}
# late <new> <old>...: after a folder was kept, copies what came in after it was copied. Nobody finds the way there any
# more, so this is all. Also for a run that was stopped right before. <old> is where it may still be in use.
late() {
  local kept item role over=false in_use=true differ=() copied="$1.copied"
  [[ -f $copied ]] || return 0
  kept=$(sed -n 's/^kept: //p' "$copied" | tail -n 1)
  if [[ -n $kept && ! $kept -ef $1 ]] && is_folder "$kept"; then
    role="$kept/coordinator.md"
    add "$kept" "$1"
    tidy "$kept" "$1"
    if there "$kept"; then echo "moved    what $1 lacked from the old folder, which is $kept now"; fi
    for item in ${differ[@]+"${differ[@]}"}; do echo "note     both had ${item#"$kept"/}, and differed: the one in $1 counts, the other is in $kept"; done
  else
    # The list is still needed while the old one is in use.
    for item in "${@:2}"; do if is_folder "$item"; then return 0; fi; done
  fi
  remove "$copied"
}
# take_links <folder>: the user's links in a folder that doesn't count, into the new place, where that has nothing of the
# name yet. The rest of it is out of date, however it got there.
take_links() {
  local item name to above
  if [[ -L $new_data ]]; then return 0; fi  # the whole folder is in a repo of theirs
  while IFS= read -r item; do
    name=${item#"$1"/} to="$new_data/${item#"$1"/}"
    case $name in coordinator.md|dashboard|state|state/*|backup/*) continue ;; esac
    # One that leads nowhere, or into this folder, is no use there.
    if [[ ! -e $item || $(readlink "$item") == "$1"/* ]] || half_done "${name##*/}"; then continue; fi
    # Never through a link of the user's, into a folder of theirs.
    above=$(dirname "$to")
    while [[ $above == "$new_data"/* && ! -L $above ]]; do above=$(dirname "$above"); done
    [[ $above == "$new_data" ]] || continue
    if is_folder "$to"; then remove_empty "$to" || continue; fi
    if [[ -L $to && ! -e $to ]]; then
      echo "note     $to was a link to $(readlink "$to"), which isn't there, so the one of $1 took its place"
      remove "$to"
    fi
    if there "$to" || ! mkdir -p "$(dirname "$to")"; then continue; fi
    copy "$item" "$to"
    echo "moved    your link $item to $to"
  done < <(find "$1" -type l ! -name settings.lock)
}
# set_aside <folder>: one that is left at an old place, beside the one in use. Only links of the user's are taken out of it:
# a "Merge: me" that is still in there must not count again.
set_aside() {
  local item left="" kept copied=""
  is_folder "$1" || return 0
  whole_links "$1" "$1"
  take_links "$1"
  while IFS= read -r item; do
    same "$item" "$new_data/${item#"$1"/}" || left+="${left:+, }${item#"$1"/}"
  done < <(find "$1" \( -type l -o -name '*.md' -type f \) ! -path "$1/coordinator.md" ! -path "$1/dashboard" ! -path "$1/state" \
    ! -path "$1/state/*" ! -path "$1/backup/*" ! -name settings.lock | sort)
  keep "$1" "$new_data" || stay "$1 couldn't be renamed"
  tidy "$kept" "$new_data"
  if there "$kept"; then echo "note     $1 wasn't in use any more, so what is in it doesn't count${left:+: $left}. It's $kept now"; fi
}
# settle <old> <new>: the folder <old> at <new>, and a link to that in its place. Whoever writes at the old
# place right in between makes a new folder there: then it goes round again.
settle() {
  local old=$1 new=$2 item differ kept role="" over=false in_use=false copied="$2.copied" tries=0
  mkdir -p "$(dirname "$new")" 2>/dev/null || stay "can't write in $(dirname "$new")"
  [[ -w $(dirname "$new") && -w $(dirname "$old") ]] || stay "can't write in $(dirname "$new") or $(dirname "$old")"
  while :; do
    if [[ -L $old ]] && ! there "$new"; then
      # The whole folder is a link to one of the user's: that link moves.
      item=$(target "$old")
      remove "$old.probe"
      ln -s "$new" "$old.probe"
      ln -s "$item" "$new"
      replace "$old.probe" "$old"
      echo "moved    $old to $new, a link to $item as before"
    elif is_folder "$old"; then
      # From the last round: a link made in a folder that was just back, and not in its place.
      item="$old/${new##*/}"
      if [[ -L $item && $item -ef $new ]]; then remove "$item"; fi
      if is_folder "$new"; then remove_empty "$new" || true; fi
      whole_links "$old" "$old"
      places+=("$new" "$new/state")
      if ! there "$new" && renames "$old" "$new" && swap "$old" "$new" "$new"; then
        echo "moved    $old to $new"
      else
        differ=()
        # Such as a volume of a container.
        if [[ $(disk "$old") != "$(disk "$(dirname "$old")")" ]]; then stay "$old is a disk of its own"; fi
        if [[ ${old##*/} == state ]]; then hold "$old"
        else
          hold "$old/state"
          role="$old/coordinator.md"
          if [[ -L $new/coordinator.md ]]; then in_use=true; fi
        fi
        add "$old" "$new"
        # The role's link comes last: with it, the new place is in use.
        item=""
        if [[ -n $role ]] && there "$role" && ! there "$new/coordinator.md"; then item="$new/coordinator.md"; copy "$role" "$item"; fi
        if ! keep "$old" "$new"; then
          if [[ -n $item ]]; then remove "$item"; fi
          stay "$old couldn't be renamed"
        fi
        late "$new"
      fi
    fi
    if ! there "$old"; then ln -s "$new" "$old" 2>/dev/null || true; fi
    if [[ -L $old && $old -ef $new ]]; then return 0; fi
    (( ++tries < 20 )) || stay "$old keeps coming back"
  done
}

# A script of the user's that links their folder at projects/ makes the link inside, if projects/ is there already.
# inside <link>: where it leads, in $inner. A relative one can be meant from one level up.
inside() {
  inner=$(target "$1" "$new_data/projects/projects")
  [[ -d $inner ]] || inner=$(target "$1" "$new_data/projects")
}
# is_inside: whether there is one, to a folder.
is_inside() {
  is_folder "$new_data/projects" && [[ -L $new_data/projects/projects ]] || return 1
  inside "$new_data/projects/projects"
  [[ -d $inner && ! $inner -ef $new_data/projects ]]
}
# has_own: whether there are settings in projects/ that the user's folder hasn't got, and says so. Only settings and notes
# count, as Finder leaves files of its own there.
has_own() {
  local item
  while IFS= read -r item; do
    if same "$item" "$inner/${item#"$new_data/projects/"}"; then continue; fi
    echo "note     $new_data/projects has settings of its own, such as ${item##*/}, so your link to $inner is inside it and doesn't count. Move them there, and run install.sh again"
    return 0
  done < <(find "$new_data/projects" ! -type d -name '*.md')
  return 1
}
# take_out: puts that link in the place of projects/, unless has_own.
take_out() {
  local kept copied=""
  if has_own; then return; fi
  keep "$new_data/projects" "$inner" || stay "$new_data/projects couldn't be renamed"
  remove "$kept/projects"
  remove_empty "$kept" || true
  echo "moved    your link to $inner out of projects/, into its place"
}
# is_out: whether a run was stopped in there, also one from before the name Heel. put_back goes on, in $out: without perl, the
# link may have no place yet.
is_out() {
  for out in "$new_data/projects.before-heel" "$new_data/projects$old_kept"; do
    if is_folder "$out" && [[ -L $out/projects || -z $(ls -A "$out") ]]; then return 0; fi
  done
  return 1
}
put_back() {
  if [[ -L $out/projects ]]; then
    inside "$out/projects"
    there "$new_data/projects" || ln -s "$inner" "$new_data/projects"
    remove "$out/projects"
  fi
  remove_empty "$out" || true
}

# in_use_at <folder>: whether an install is there, by the role's link.
in_use_at() { [[ -L $1/coordinator.md ]]; }
# look: what there is to do, in $todo, $from and $stale. Again once this has the lock, as another run may have done it meanwhile.
look() {
  local place
  # A link of the user's to a folder that isn't there now, such as on a disk that isn't connected: nothing takes its place.
  for place in "$old_data" "$new_data"; do
    if [[ -L $place && ! -e $place ]] && ! stopped_swap "$place" && { [[ $place == "$new_data" ]] || ! is_own_link "$place"; }; then
      said=true
      echo "missing  $place is a link to $(readlink "$place"), and that isn't there. Bring it back, or remove the link to start without it, and run install.sh again" >&2
      exit 1
    fi
  done

  # What there is to do: a real folder at an old place, or a link there that isn't ours. But not one that has the new
  # place as a link of the user's to it.
  # Once the new place has the role's link, it counts, and has all that a stopped run was to copy. A real folder at an
  # old place is a leftover then, or was made since.
  from="" todo=() stale=()
  if is_folder "$old_data" && [[ ! $old_data -ef $new_data ]]; then
    if in_use_at "$new_data"; then stale+=("$old_data"); else todo+=("$old_data"); from=$old_data; fi
  fi
  if [[ -L $old_data && -d $old_data && ! $old_data -ef $new_data ]]; then
    # Moved before, with another XDG_CONFIG_HOME: it stays there. Any other link is the user's own folder.
    if [[ $(readlink "$old_data") == /?*/"${new_data##*/}" && -L $old_data/coordinator.md && -L $old_data/state ]]; then new_data=$(readlink "$old_data")
    elif ! there "$new_data"; then todo+=("$old_data")
    else
      echo "note     $old_data is a link to $(readlink "$old_data"), and that is what counts, not $new_data: remove one of the two" >&2
      exit 0
    fi
  fi
  if [[ -d $older_data && ! $older_data -ef $new_data && ! $older_data -ef $old_data ]]; then
    # Beside another one it only counts if it is the install, and that other one isn't.
    if is_folder "$older_data" && { in_use_at "$new_data" || in_use_at "$old_data" || { there "$old_data" && ! in_use_at "$older_data"; }; }; then
      stale+=("$older_data")
    elif is_folder "$older_data" || { ! there "$old_data" && ! there "$new_data"; }; then
      todo+=("$older_data")
      if [[ -z $from ]] && is_folder "$older_data"; then from=$older_data; fi
    fi
  fi
}
look
# splits: whether its state/ is still to be moved. Not into the folder itself, by an XDG_STATE_HOME of ~/.config.
splits() {
  is_folder "$new_data" && [[ $new_state/ != "$new_data"/* ]] && ! [[ -L $new_data/state && -d $new_data/state ]]
}
is_late() { [[ -e $new_data.copied || -e $new_state.copied ]]; }
# gone: whether a link of ours at an old place leads nowhere, as when someone cleared the new one, or isn't there yet, as
# after a run that was stopped. It's in $place then.
gone() {
  for place in "$old_data" "$older_data"; do
    if [[ -L $place.probe ]] || { [[ -L $place && ! -e $place ]] && is_own_link "$place"; }; then return 0; fi
  done
  return 1
}
# is_found: whether who has no XDG_CONFIG_HOME, or another one, finds the folder too.
is_found() { [[ $new_data == "$home_data" ]] || there "$home_data"; }
if [[ ${#todo[@]} -eq 0 && ${#stale[@]} -eq 0 && -d $new_data ]] && ! gone && is_found && ! splits && ! is_inside && ! is_out && ! is_late; then exit 0; fi
if $dry; then
  for place in ${todo[@]+"${todo[@]}"}; do echo "would move $place to $new_data, and leave a link to it there"; done
  for place in ${stale[@]+"${stale[@]}"}; do echo "would put $place aside, as it isn't in use any more, and take only your links out of it"; done
  if gone; then echo "would link $place -> $new_data, for what still goes by its old place"; fi
  is_found || echo "would link $home_data -> $new_data, for what doesn't have your XDG_CONFIG_HOME"
  # What is only for the user to do is no "would": get.sh takes each of those for something left to do.
  if is_inside && ! has_own; then echo "would put your link to $inner in the place of $new_data/projects, which it is inside of"; fi
  if [[ $new_state/ != "$new_data"/* ]] && { is_folder "$new_data/state" || is_folder "${from:-/nowhere}/state"; }; then echo "would move its state/ to $new_state, and leave a link to it there"; fi
  exit 0
fi

keep_in "$new_data" && keep_in "$new_state" || exit 1
mkdir -p "$HOME/.claude" 2>/dev/null || true
[[ -w $HOME/.claude ]] || stay "can't write in $HOME/.claude"
take "$lock" 60 || stay "another install has been moving them for a minute"
locked=true
for place in "$new_data" "$new_state"; do if stopped_swap "$place"; then remove "$place"; fi; done
for place in "$old_data" "$older_data" "$new_data/state" "$new_data/projects"; do put_link "$place"; done
look
# Nobody writes settings meanwhile, an older version neither: they all take this lock.
for place in "$old_data/state" "$older_data/state" "$new_data/state"; do [[ ! -d $place ]] || hold "$place"; done
places+=("$new_state")
# A copy first, once: of the settings as they were, links as links.
if [[ -n $from && ! -e $from/backup/before-move ]] && ! there "$new_data"; then
  half="$from/backup/before-move.new-copy" over=true in_use=false copied="" role="" differ=()
  mkdir -p "$half" || stay "can't write in $from"
  for item in settings.md projects; do
    # Of a run that was stopped, and the user has made a link of a folder since, or the other way round.
    if [[ -L $half/$item ]]; then remove "$half/$item"
    elif is_folder "$half/$item" && ! is_folder "$from/$item"; then rename "$half/$item" "$half/$item.earlier-$$"; fi
    if is_folder "$from/$item"; then add "$from/$item" "$half/$item"
    elif there "$from/$item"; then copy "$from/$item" "$half/$item"; fi
  done
  whole_links "$half" "$from"
  rename "$half" "$from/backup/before-move"
fi
late "$new_data" "$old_data" "$older_data"
# The one with the settings first: until they are there, nothing may lead to the new place.
for place in ${todo[@]+"${todo[@]}"} "$old_data" "$older_data"; do
  there "$place" || continue
  case " ${stale[*]-} " in *" $place "*) set_aside "$place"; continue ;; esac
  if [[ -L $place && ! -e $place ]]; then  # a link of ours, unless it's an old one of the user's
    is_own_link "$place" || continue
    remove "$place"
  # Another folder of the user's, which doesn't count.
  elif [[ -L $place && $place == "$older_data" && ! $place -ef $new_data ]] && there "$new_data"; then continue; fi
  there "$place" || mkdir -p "$new_data"
  if [[ ! -L $place && $place -ef $new_data ]]; then continue; fi
  settle "$place" "$new_data"
done
there "$new_data" || mkdir -p "$new_data"  # a new install
if ! is_found && keep_in "$home_data"; then { mkdir -p "$(dirname "$home_data")" && ln -s "$new_data" "$home_data"; } 2>/dev/null || true; fi
late "$new_data" "$old_data" "$older_data"  # its list, if the one it was for was put aside
if [[ -L $new_data/state && -d $new_data/state ]]; then late "$new_state" "$new_data/state"; fi
if splits; then
  if [[ -L $new_data/state ]]; then remove "$new_data/state"; fi  # to where it was on another machine
  is_folder "$new_data/state" || mkdir -p "$new_state"
  settle "$new_data/state" "$new_state"
fi
if is_out; then put_back; fi
if is_inside; then take_out; fi
