#!/usr/bin/env bash
# release/release.sh: which tags may become a release, and its notes. gh is a fake, so nothing is published.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
release="$root/release/release.sh"

# released <tag> [draft|prerelease]
released() {
  jq -nc --arg tag "$1" --arg kind "${2:-}" \
    '{tagName: $tag, isDraft: ($kind == "draft"), isPrerelease: ($kind == "prerelease")}' >>"$FAKE/releases"
}
# merge <number> <title>: a pull request merged into main, as GitHub's merge button does.
merge() {
  git switch -q -c "topic-$1"
  git commit -q --allow-empty -m "wip: a step of $1"
  git switch -q main
  git merge -q --no-ff -m "Merge pull request #$1 from someone/feat/topic-$1" -m "$2" "topic-$1"
}
direct() { git commit -q --allow-empty -m "$1"; }
push() { git push -q origin main; }
# version <version>: what the plugin's manifest says from then on.
version() { printf 'id = "x"\nversion = "%s"\nmin_herdr_version = "9.9.9"\n' "$1" >herdr-plugin.toml; git add herdr-plugin.toml; direct "chore: $1"; push; }

only_a_version_is_taken() {
  local tag
  for tag in v1 v1.2 0.1.0 v0.1.0-rc.1 v01.0.0 v1.2.3.4 vnext "v1.2.3 " panes-abc; do
    git tag "$tag" 2>/dev/null
    exits 1 "$release" check "$tag"; has "isn't a version"
  done
  version 0.1.0; git tag v0.1.0
  passes "$release" check v0.1.0; has "after no release yet"
  exits 1 "$release" check v0.2.0; has "there is no tag v0.2.0"
}

only_a_commit_of_main_is_taken() {
  git switch -q -c feat/other; direct "feat: not merged"; git tag v0.1.0
  exits 1 "$release" check v0.1.0; has "isn't on main"
  # Not one from inside a merged branch either.
  git switch -q main; merge 1 "feat: one"; push
  git tag v0.1.1 topic-1; exits 1 "$release" check v0.1.1; has "isn't on main"
  # An annotated tag, on a commit that main has moved on from.
  version 0.1.2; git tag -a -m "a version" v0.1.2; direct "fix: later"; push
  passes "$release" check v0.1.2
}

only_a_higher_version_is_taken() {
  released v0.9.0; released v0.10.0; released v0.2.0
  released v3.0.0 draft; released v3.0.0-rc.1 prerelease; released panes-0123456789ab prerelease
  local tag
  for tag in v0.9.1 v0.10.0 v0.10.1 v1.0.0; do version "${tag#v}"; git tag "$tag"; done
  exits 1 "$release" check v0.9.1; has "higher than the last release, v0.10.0"
  exits 1 "$release" check v0.10.0; has "released already"
  passes "$release" check v0.10.1
  passes "$release" check v1.0.0
  touch "$FAKE/gh-down"
  exits 1 "$release" check v1.0.0; has "couldn't ask GitHub"
  exits 1 "$release" notes v1.0.0
}

# herdr's marketplace shows the manifest's version, and so does herdr.
only_the_plugins_version_is_taken() {
  git tag v0.1.0; exits 1 "$release" check v0.1.0; has "herdr-plugin.toml says version nothing"
  version 0.1.0; git tag v0.1.1; exits 1 "$release" check v0.1.1
  has "says version 0.1.0 at"; has "change it to 0.1.1 on main first"
}

notes_are_grouped_with_their_pull_requests() {
  merge 1 "feat: before"; git tag v0.1.0; released v0.1.0
  merge 2 "feat: the first new thing"
  merge 3 "fix(panes): start-lead.sh finds <name>"
  merge 4 "docs: a better README"
  merge 5 "No type at all"
  merge 6 "feat!: a new name"
  direct "fix: squashed (#7)"
  direct "feat: straight to main"; local hash; hash=$(git rev-parse --short=7 HEAD)
  git tag v0.2.0  # its checks failed: no release, so what it has is still new
  merge 8 ""
  passes "$release" notes v0.3.0
  equals "${out%%## Get it*}" "## Added

- Straight to main ($hash)
- **Breaking:** A new name (#6)
- The first new thing (#2)

## Fixed

- Squashed (#7)
- start-lead.sh finds \\<name> (#3)

## Other

- feat/topic-8 (#8)
- No type at all (#5)
- A better README (#4)

"
  has "/compare/v0.1.0...v0.3.0"
  has "releases/tag/panes-$program_key"
  lacks "The first version"
}

a_hyphenated_word_gets_a_capital_and_a_name_does_not() {
  merge 1 "feat: per-project settings"
  merge 2 "feat: read-only, for now"
  merge 3 "feat: heel-watch waits"
  merge 4 "feat: Heel on Linux"
  passes "$release" notes v0.1.0
  has "- Per-project settings (#1)"; has "- Read-only, for now (#2)"
  has "- heel-watch waits (#3)"; has "- Heel on Linux (#4)"
}

the_links_lead_where_they_say() {
  merge 1 "feat: one"
  passes "$release" notes v0.1.0
  has "(https://herdr.dev/tui/)"  # its front page is another program
  local part
  part=$(grep -oE 'README\.md#[a-z-]+' <<<"$out" | cut -d'#' -f2)
  [[ -n $part ]] || fail "no link to a part of the README: $out"
  sed -n 's/^## //p' "$root/README.md" | tr '[:upper:] ' '[:lower:]-' | grep -x -- "$part" >/dev/null || fail "the README has no part #$part"
}

# Nobody is notified by a name in a title, and code stays as it was written.
# shellcheck disable=SC2016  # the backticks are the titles' own
names_in_a_title_are_harmless() {
  merge 1 'feat: thanks @someone and @org/team'
  merge 2 'fix: `@types/node` and `<name>`, by @someone for <name>'
  merge 3 'docs: one ` and @someone'
  merge 4 'docs: ` @someone ``'
  merge 5 'docs: \`@someone\`'
  direct 'feat: @someone, straight to main'
  passes "$release" notes v0.1.0
  has '- Thanks @&#8203;someone and @&#8203;org/team (#1)'
  has '- `@types/node` and `<name>`, by @&#8203;someone for \<name> (#2)'
  has '- One ` and @&#8203;someone (#3)'
  has '- ` @&#8203;someone `` (#4)'
  has '- \`@&#8203;someone\` (#5)'
  has '- @&#8203;someone, straight to main ('
}

the_first_release_covers_everything() {
  merge 1 "feat!: one"; merge 2 "fix: two"
  passes "$release" notes v0.1.0
  has "The first version of Heel."
  has "- One (#1)"; lacks "Breaking"; has "- Two (#2)"
  has "/commits/v0.1.0"
}

nothing_new_is_no_release() {
  git tag v0.1.0; released v0.1.0
  exits 1 "$release" notes v0.1.1; has "nothing was merged since v0.1.0"
}

publishing_creates_the_release() {
  version 0.1.0; merge 1 "feat: one"; push; git tag v0.1.0
  git rev-parse HEAD >"$FAKE/remote-commit"
  # Not without the panes' program.
  HEEL_PANES_TRIES=1 exits 1 "$release" publish v0.1.0; has "panes-$program_key, isn't published"
  released "panes-$program_key" prerelease
  passes "$release" publish v0.1.0
  called "gh release create v0.1.0 --verify-tag --latest --title Heel 0.1.0"
  grep -qx -- "- One (#1)" "$FAKE/created" || fail "the notes aren't in it: $(cat "$FAKE/created")"
}

a_tag_that_moved_is_not_published() {
  version 0.1.0; merge 1 "feat: one"; push; git tag v0.1.0
  released "panes-$program_key" prerelease
  echo 0000 >"$FAKE/remote-commit"
  exits 1 "$release" publish v0.1.0; has "was moved"
  direct "feat: two"; push
  exits 1 "$release" publish v0.1.0; has "isn't what is checked out"
  not_called "gh release create"
}

both_mac_programs_must_start() {
  local name
  # shellcheck disable=SC2120  # release.sh gives them
  uname() { case $1 in -s) echo "${OS:-Darwin}" ;; *) echo arm64 ;; esac; }
  export -f uname
  released "panes-$program_key" prerelease
  mkdir "$FAKE/programs"
  # shellcheck disable=SC2016  # those are for the program
  for name in arm64 x86_64; do printf '#!/bin/sh\necho "%s $1" >>"$FAKE/started"\n' "$name" >"$FAKE/programs/heel-macos-$name"; done
  sums() { (cd "$FAKE/programs" && shasum -a 256 heel-*) >"$T/sums"; mv "$T/sums" "$FAKE/programs/SHA256SUMS"; }
  sums
  passes "$release" start; has "heel-macos-arm64 starts"; has "heel-macos-x86_64 starts"
  [[ $(cat "$FAKE/started") == $'arm64 theme\nx86_64 theme' ]] || fail "not both were started: $(cat "$FAKE/started")"
  # A real one is in no clone there. And the folder it's run in can have scripts of the same names: none of them runs.
  mv "$FAKE/programs/heel-macos-arm64" "$T/arm64"; cp "$program" "$FAKE/programs/heel-macos-arm64"; sums
  passes "$release" start; has "heel-macos-arm64 starts"
  local script="$T/else/skills/heel-kickoff/start-lead.sh"
  mkdir -p "$T/else/bin" "${script%/*}"; printf '#!/bin/sh\ntouch "%s/ran"\n' "$T" | tee "$script" >"$T/else/bin/installed.sh"
  chmod +x "$script" "$T/else/bin/installed.sh"; git init -q "$T/else"
  (cd "$T/else" && passes "$FAKE/programs/heel-macos-arm64" theme && exits 127 "$FAKE/programs/heel-macos-arm64" start-worker fix/x) || fail "not as it should be elsewhere"
  [[ ! -e $T/ran ]] || fail "it ran a script of the folder it's in"
  mv "$T/arm64" "$FAKE/programs/heel-macos-arm64"
  # One that is signed wrong is killed as it starts.
  printf '#!/bin/sh\nkill -9 $$\n' >"$FAKE/programs/heel-macos-x86_64"
  exits 1 "$release" start; has "isn't the one that was built"
  sums; exits 1 "$release" start; has "heel-macos-x86_64 of panes-$program_key doesn't start"
  OS=Linux exits 1 "$release" start; has "needs a Mac"
}

check only_a_version_is_taken
check only_a_commit_of_main_is_taken
check only_a_higher_version_is_taken
check only_the_plugins_version_is_taken
check notes_are_grouped_with_their_pull_requests
check a_hyphenated_word_gets_a_capital_and_a_name_does_not
check the_links_lead_where_they_say
check names_in_a_title_are_harmless
check the_first_release_covers_everything
check nothing_new_is_no_release
check both_mac_programs_must_start
check publishing_creates_the_release
check a_tag_that_moved_is_not_published
finish
