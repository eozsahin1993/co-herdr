# shellcheck shell=bash disable=SC2030,SC2031,SC2034,SC2154  # shared with the files that source this and lib.sh
# Shared by test-move.sh, test-move-stopped.sh and test-move-copied.sh, after lib.sh: homes from before the move, and what has to be there after it.

places() {
  old="$HOME/.claude/co-herdr" older="$HOME/.claude/herdr-coord" new="$HOME/.config/heel" state="$HOME/.local/state/heel"
  mkdir -p "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
}
# another_home: a new one for the next case. Nothing is deleted for it.
another_home() {
  HOME=$(mktemp -d "$T/home.XXXXXX") || fail "mktemp -d gave no folder"
  export XDG_CONFIG_HOME="$HOME/.config"
  mkdir "$HOME/.claude"; places
}
# stand_in <folder> <tool> <script>: a stand-in for that tool in the folder. $real is the one it stands for.
stand_in() {
  mkdir -p "$1"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\nreal=%q\n%s\nexec "$real" "$@"\n' "$(command -v "$2")" "$3" >"$1/$2"; chmod +x "$1/$2"
}
# another_disk: from here on nothing can be renamed from one folder to another, as between two disks. mv would copy and
# delete then, which must never be: it leaves a mark.
another_disk() {
  # shellcheck disable=SC2016  # for the scripts it writes
  stand_in "$T/disk" ln '[[ $1 == -s || ${!#} != *.probe ]] || exit 1'
  # shellcheck disable=SC2016
  stand_in "$T/disk" perl '[[ $# -lt 4 || ${3%/*} == "${4%/*}" ]] || exit 1'
  stand_in "$T/disk" mv "from=\${@: -2:1} to=\${!#}; [[ \${from%/*} == \"\${to%/*}\" ]] || { echo \"\$*\" >>\"$T/crossed\"; exit 1; }"
  PATH="$T/disk:$PATH"
}
# in_trouble <what>: the call of the system by which a folder and its link trade places does that instead, in perl. The link is
# made by then. Each time leaves a mark.
in_trouble() {
  export TROUBLE=$1
  [[ ! -d $T/trouble ]] || return 0
  # shellcheck disable=SC2016  # for the script it writes
  stand_in "$T/trouble" perl 'case ${2:-} in *"syscall("*)
    set -- "$1" "sub trouble { open(my \$mark, \">>\", \"'"$T"'/troubled\"); close(\$mark); $TROUBLE } ${2//syscall(/trouble(}" "${@:3}" ;; esac'
  PATH="$T/trouble:$PATH"
}
without_perl() { mkdir -p "$T/noperl"; printf '#!/bin/sh\nexit 127\n' >"$T/noperl/perl"; chmod +x "$T/noperl/perl"; PATH="$T/noperl:$PATH"; }
setting() { "$root/skills/heel-settings/settings.sh" --project app get "$1"; }
leads_to() { [[ -L $1 ]] || fail "$1 is no link"; equals "$(readlink "$1")" "$2"; }
no_file() { [[ ! -e $1 && ! -L $1 ]] || fail "$1 is there"; }
listing() { (cd "$1" && find . -type f -exec cksum {} + | sort; find . -type l -exec readlink {} \; | sort); }

# in_place [new]: one folder with it all, the rest are links, and nothing half done is left. On a new machine there is no
# link at an old place.
in_place() {
  local left at=$old
  [[ -d $new && ! -L $new ]] || fail "$new is no folder of its own"
  if [[ ${1:-} == new ]]; then no_file "$old"; no_file "$older"; at=$new; else leads_to "$old" "$new"; fi
  leads_to "$new/state" "$state"
  [[ -r $at/coordinator.md && -x $at/dashboard/status-line.sh ]] || fail "the role or the status line is gone in $at"
  # One look at it all. A lock of a process that was killed doesn't count, and is no link to a file.
  while IFS= read -r left; do
    case $left in
      */settings.lock|*.moving) ! kill -0 "$(readlink "$left")" 2>/dev/null || fail "a live process holds $left" ;;
      *) [[ -L $left && -e $left ]] || fail "it's half done, or leads nowhere: $left" ;;
    esac
  done < <(find "$HOME" -type l -o -name '*.new-moved' -o -name '*.new-copy' -o -name '*.new-[0-9]*' -o -name '*.probe' -o -name '*.copied')
  no_file "$T/crossed"
}
# again: another install changes nothing.
again() {
  local before; before=$(listing "$HOME")
  passes "${1:-$root/install.sh}"; lacks "moved "; lacks "linked "; lacks "both had"
  # get.sh takes any "would" for something left to do.
  passes "$root/bin/move.sh" --dry-run; lacks would
  equals "$(listing "$HOME")" "$before"
}

# installed <folder>: an install from before the move, without settings. before <folder>: with some.
installed() {
  mkdir -p "$1/state"
  ln -s "$root/roles/coordinator.md" "$1/coordinator.md"; ln -s "$root/dashboard" "$1/dashboard"
}
before() {
  installed "$1"
  mkdir -p "$1/projects/notes" "$1/backup/projects"
  printf '# All projects\n\n- Review: thorough\n' >"$1/settings.md"
  printf '# app\n\n- Merge: me\n' >"$1/projects/app.md"
  printf '# app\n\n- a rule\n' >"$1/projects/notes/app.md"
  echo earlier >"$1/backup/projects/app.md"; echo '{"at": 1}' >"$1/state/limits.json"
}
kept_all() {
  equals "$(setting Review) $(setting Merge)" "thorough me"
  grep -qx -- '- a rule' "$new/projects/notes/app.md" || fail "the rule is gone"
  equals "$(cat "$new/backup/projects/app.md")" earlier
  equals "$(cat "$state/limits.json")" '{"at": 1}'
}

# own_repos: the settings in two repos of the user's, each with a script that links them at the old place.
own_repos() {
  mkdir -p "$HOME/setup/my" "$HOME/dots/heel/projects/notes"
  printf '# All projects\n\n- Review: thorough\n' >"$HOME/setup/my/heel.md"
  printf '# app\n\n- Merge: me\n' >"$HOME/dots/heel/projects/app.md"
  printf '# app\n\n- a rule\n' >"$HOME/dots/heel/projects/notes/app.md"
  cat >"$HOME/setup/install" <<'SCRIPT'
mkdir -p "$HOME/.claude/co-herdr" && ln -sfn "$HOME/setup/my/heel.md" "$HOME/.claude/co-herdr/settings.md"
SCRIPT
  cat >"$HOME/dots/install" <<'SCRIPT'
mkdir -p "$HOME/.claude/co-herdr" && ln -sfn "$HOME/dots/heel/projects" "$HOME/.claude/co-herdr/projects"
SCRIPT
  repos=$(listing "$HOME/setup"; listing "$HOME/dots")
}
their_scripts() {
  sh -e "$HOME/setup/install" || fail "a script of the user's failed"
  sh -e "$HOME/dots/install" || fail "a script of the user's failed"
}
# late_scripts: the same on a new machine, after the install. The next `heel` brings in what they link.
late_scripts() { their_scripts; passes "$root/bin/heel" --version; }
links_arrived() {
  leads_to "$new/settings.md" "$HOME/setup/my/heel.md"; leads_to "$new/projects" "$HOME/dots/heel/projects"
  equals "$(listing "$HOME/setup"; listing "$HOME/dots")" "$repos"
  equals "$(setting Review) $(setting Merge)" "thorough me"
  # One set: what is written by the old path and by the new one is the same file.
  passes "$root/skills/heel-settings/settings.sh" --project app set Review none
  grep -qx -- '- Review: none' "$HOME/dots/heel/projects/app.md" || fail "it was written elsewhere"
  passes "$root/skills/heel-settings/settings.sh" --project app remove Review
}

# --- Killed at each step: for test-move-stopped.sh and test-move-copied.sh ---

# quick_setting: straight from the files, as settings.sh would take most of the time here.
quick_setting() { local data; data=$("$root/bin/installed.sh"); sed -n "s/^- $1: //p" "$data/projects/app.md" "$data/settings.md" | head -n 1; }
links_there() { in_place; links_only; }
links_only() {
  leads_to "$new/settings.md" "$HOME/setup/my/heel.md"; leads_to "$new/projects" "$HOME/dots/heel/projects"
  equals "$(listing "$HOME/setup"; listing "$HOME/dots")" "$repos"
}

# Killed right before each step in turn, the next install ends up at the same.
stopped_at() { # <the user's setup> <n>
  another_home; "$1"; echo 0 >"$T/steps"
  { STOP_AT=$2 PATH="$T/stops:$PATH" "$root/bin/move.sh"; } >/dev/null 2>&1
}
stops() {
  local tool
  mkdir "$T/stops"
  for tool in perl mv ln cp rm rmdir mkdir; do
    cat >"$T/stops/$tool" <<TOOL
#!/bin/bash
read -r n <"$T/steps"; n=\$((n + 1)); echo \$n >"$T/steps"
[[ \$n != "\$STOP_AT" ]] || { kill -9 \$PPID; exit 1; }
exec $(command -v "$tool") "\$@"
TOOL
    chmod +x "$T/stops/$tool"
  done
}
# stopped_anywhere <the user's setup> <what has to be there after it> [<first step> <every how many> [<set something in between>]]
# move.sh waits 0.2 seconds whenever it takes over the lock of one that was killed, as another may do so at the same time. Here is no
# other, and that was a third of the time. So the next run gets a `sleep` that skips those, unless with pause=real.
stopped_anywhere() {
  local n next=$PATH
  stops
  # shellcheck disable=SC2016  # for the script it writes
  if [[ ${pause:-} != real ]]; then stand_in "$T/awake" sleep '[[ $1 != 0.2 ]] || exit 0'; next="$T/awake:$PATH"; fi
  for (( n = ${3:-1}; n < 200; n += ${4:-1} )); do
    if stopped_at "$1" "$n"; then break; fi
    [[ ${early:-} == no ]] || equals "$(setting Review) $(setting Merge)" "thorough me"  # also before the next install
    # What the user sets until then counts, whatever was copied before.
    if [[ -n ${5:-} ]]; then passes "$root/skills/heel-settings/settings.sh" --project app set Workers "$n"; fi
    PATH=$next passes "$root/bin/move.sh"; "$2"
    if [[ -n ${5:-} ]]; then equals "$(setting Workers)" "$n"; fi
    (( n % 5 )) || again "$root/bin/move.sh"
  done
  (( n > 5 && n < 200 )) || fail "it was stopped $n times"
  echo "      stopped up to step $((n - ${4:-1}))"
}
all_there() { in_place; kept_all; }

# checks <name>...: as `check` for each.
checks() { local name; for name in "$@"; do check "$name"; done; }
