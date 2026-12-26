#!/usr/bin/env bash
# install.sh, mostly with --dry-run, and the frontmatter of the skills it links.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# Everything in HOME: each path, with a file's checksum or a link's target.
snapshot() {
  find "$HOME" | sort | while IFS= read -r p; do
    if [[ -L $p ]]; then echo "$p -> $(readlink "$p")"
    elif [[ -f $p ]]; then echo "$p $(cksum <"$p")"
    else echo "$p"; fi
  done
}

dry_run() {
  local before after
  before=$(snapshot)
  passes "$root/install.sh" --dry-run
  after=$(snapshot)
  [[ $before == "$after" ]] || fail "it changed HOME:" "$(diff <(echo "$before") <(echo "$after"))"
}

an_empty_home_is_reported_and_left_empty() {
  rm -rf "$HOME"; mkdir "$HOME"
  dry_run
  has "would link $HOME/.local/bin/coordinator -> $root/bin/coordinator"
  has "would link $HOME/.claude/herdr-coord/coordinator.md -> $root/roles/coordinator.md"
  has "would link $HOME/.claude/herdr-coord/dashboard -> $root/dashboard"
  local skill
  for skill in "$root"/skills/*/; do
    skill=$(basename "$skill")
    has "would link $HOME/.claude/skills/$skill -> $root/skills/$skill"
  done
  has "would install herdr's skill"
}

files_in_the_way_are_reported_and_left_alone() {
  mkdir -p "$HOME/.local/bin" "$HOME/.claude/skills/herdr" "$HOME/.claude/coordinator/projects"
  echo mine >"$HOME/.local/bin/coordinator"
  ln -s nowhere "$HOME/.claude/skills/watch"
  echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  echo old >"$HOME/.claude/coordinator/projects/app.md"
  dry_run
  has "would keep $HOME/.local/bin/coordinator as $HOME/.local/bin/coordinator.before-herdr-coord"
  has "would keep $HOME/.claude/skills/watch as"
  has "would move $HOME/.claude/coordinator/projects/app.md to $HOME/.claude/herdr-coord/projects/app.md"
  has "ok       $HOME/.claude/skills/herdr/SKILL.md"
}

links_already_there_are_ok() {
  dry_run
  has "ok       $HOME/.claude/skills/coord-settings"
  lacks "would link $HOME/.claude/skills/coord-settings"
}

remote_control_for_every_session_is_pointed_out() {
  echo '{"remoteControlAtStartup": true}' >"$HOME/.claude/settings.json"
  dry_run
  has "remoteControlAtStartup is true"
}

# As after /coordinator became /coord. Links to elsewhere aren't ours to remove.
a_link_to_a_skill_that_is_gone_is_removed() {
  local skills="$HOME/.claude/skills"
  mkdir -p "$skills/herdr"; echo skill >"$skills/herdr/SKILL.md"
  ln -s "$root/skills/coordinator" "$skills/coordinator"
  ln -s "$T/gone" "$skills/theirs"
  dry_run
  has "would remove $skills/coordinator,"
  lacks "would remove $skills/theirs"
  passes "$root/install.sh"
  [[ ! -L $skills/coordinator ]] || fail "the old link is still there"
  [[ -L $skills/theirs ]] || fail "it removed a link to elsewhere"
  equals "$(readlink "$skills/coord")" "$root/skills/coord"
}

# In double quotes, a description is YAML when it's a JSON string: no YAML parser needed.
every_skills_description_is_whole() {
  local file line
  for file in "$root"/skills/*/SKILL.md; do
    line=$(sed -n 's/^description: //p' "$file")
    jq -e 'type == "string"' <<<"$line" >/dev/null 2>&1 || fail "$file: its description breaks off, or isn't in double quotes"
  done
}

# It comes first in a list larger than a pipe holds.
gh_stack_is_found_in_a_long_list() {
  mkdir "$T/bin"
  cat >"$T/bin/gh" <<'GH'
#!/bin/sh
[ "$1" = extension ] || exit 0
exec awk 'BEGIN { print "gh stack\tgithub/gh-stack\tv1"; for (i = 0; i < 50000; i++) print "gh other\texample/gh-other\tv1" }'
GH
  chmod +x "$T/bin/gh"
  PATH="$T/bin:$PATH" dry_run
  lacks "gh stack isn't installed"
}

check an_empty_home_is_reported_and_left_empty
check files_in_the_way_are_reported_and_left_alone
check links_already_there_are_ok
check remote_control_for_every_session_is_pointed_out
check a_link_to_a_skill_that_is_gone_is_removed
check every_skills_description_is_whole
check gh_stack_is_found_in_a_long_list
finish
