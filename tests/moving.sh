# shellcheck shell=bash disable=SC2030,SC2031,SC2034,SC2154  # shared with the files that source this and lib.sh
# Shared by test-move.sh and test-move-stopped.sh, after lib.sh: homes from before the move, and what has to be there after it.

places() {
  old="$HOME/.claude/co-herdr" older="$HOME/.claude/herdr-coord" new="$HOME/.config/co-herdr" state="$HOME/.local/state/co-herdr"
  mkdir -p "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
}
# another_home: a new one for the next case. Nothing is deleted for it.
another_home() {
  HOME=$(mktemp -d "$T/home.XXXXXX") || fail "mktemp -d gave no folder"
  mkdir "$HOME/.claude"; places
}
setting() { "$root/skills/coh-settings/settings.sh" --project app get "$1"; }
leads_to() { [[ -L $1 ]] || fail "$1 is no link"; equals "$(readlink "$1")" "$2"; }
no_file() { [[ ! -e $1 && ! -L $1 ]] || fail "$1 is there"; }
listing() { (cd "$1" && find . -type f -exec cksum {} + | sort; find . -type l -exec readlink {} \; | sort); }

# in_place: one folder with it all, the rest are links, and nothing half done is left.
in_place() {
  local left
  # A lock of a process that was killed doesn't count, and is no link to a file.
  while IFS= read -r left; do
    ! kill -0 "$(readlink "$left")" 2>/dev/null || fail "a live process holds $left"
  done < <(find "$HOME" -name settings.lock -o -name '*.moving')
  [[ -d $new && ! -L $new ]] || fail "$new is no folder of its own"
  leads_to "$old" "$new"; leads_to "$new/state" "$state"
  [[ -r $old/coordinator.md && -x $old/dashboard/status-line.sh ]] || fail "the role or the status line is gone at the old place"
  left=$(find "$HOME" \( -name '*.new-*' -o -name '*.probe' \)); equals "$left" ""
  left=$(find "$HOME" -type l ! -name settings.lock ! -name '*.moving' ! -exec test -e {} \; -print); equals "$left" ""
}
# again: another install changes nothing.
again() {
  local before; before=$(listing "$HOME")
  passes "${1:-$root/install.sh}"; lacks "moved "; lacks "linked "; lacks "both had"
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
  mkdir -p "$HOME/setup/my" "$HOME/dots/co-herdr/projects/notes"
  printf '# All projects\n\n- Review: thorough\n' >"$HOME/setup/my/co-herdr.md"
  printf '# app\n\n- Merge: me\n' >"$HOME/dots/co-herdr/projects/app.md"
  printf '# app\n\n- a rule\n' >"$HOME/dots/co-herdr/projects/notes/app.md"
  cat >"$HOME/setup/install" <<'SCRIPT'
mkdir -p "$HOME/.claude/co-herdr" && ln -sfn "$HOME/setup/my/co-herdr.md" "$HOME/.claude/co-herdr/settings.md"
SCRIPT
  cat >"$HOME/dots/install" <<'SCRIPT'
mkdir -p "$HOME/.claude/co-herdr" && ln -sfn "$HOME/dots/co-herdr/projects" "$HOME/.claude/co-herdr/projects"
SCRIPT
  repos=$(listing "$HOME/setup"; listing "$HOME/dots")
}
their_scripts() {
  sh -e "$HOME/setup/install" || fail "a script of the user's failed"
  sh -e "$HOME/dots/install" || fail "a script of the user's failed"
}
links_arrived() {
  leads_to "$new/settings.md" "$HOME/setup/my/co-herdr.md"; leads_to "$new/projects" "$HOME/dots/co-herdr/projects"
  equals "$(listing "$HOME/setup"; listing "$HOME/dots")" "$repos"
  equals "$(setting Review) $(setting Merge)" "thorough me"
  # One set: what is written by the old path and by the new one is the same file.
  passes "$root/skills/coh-settings/settings.sh" --project app set Review none
  grep -qx -- '- Review: none' "$HOME/dots/co-herdr/projects/app.md" || fail "it was written elsewhere"
  passes "$root/skills/coh-settings/settings.sh" --project app remove Review
}

# checks <name>...: as `check` for each, three at a time, as they are slow. Their output keeps the order.
checks() {
  local outputs name i=0 pids=()
  outputs=$(mktemp -d) && [[ -n $outputs ]] || { echo "FAIL  $suite: mktemp -d gave no folder"; exit 1; }
  for name in "$@"; do
    while (( $(jobs -rp | wc -l) >= 3 )); do sleep 0.1; done
    ( failures=0; check "$name"; exit "$failures" ) >"$outputs/$name" 2>&1 & pids+=($!)
  done
  for name in "$@"; do wait "${pids[$i]}" || failures=$((failures + 1)); cat "$outputs/$name"; i=$((i + 1)); done
}
