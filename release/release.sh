#!/usr/bin/env bash
# Releases of Heel. Pushing a version's tag, such as v0.1.0, runs this in CI
# (.github/workflows/release.yml). Only `publish` changes anything.
#
#   release.sh check <tag>             may this tag become a release? Says why not
#   release.sh notes <tag> [<commit>]  its notes, to see them before the tag is there: for that
#                                      commit, or HEAD
#   release.sh start                   on a Mac with Apple silicon: do both Mac programs start?
#   release.sh publish <tag>           create the release on GitHub
#
# The notes are made from the titles of the pull requests merged since the last release: feat: is
# under Added, fix: under Fixed, and anything else under Other.
set -euo pipefail

here=$(cd -P "$(dirname "$0")/.." && pwd)
# shellcheck source=bin/version.sh
source "$here/bin/version.sh"
# shellcheck source=dashboard/binary.sh
source "$here/dashboard/binary.sh"
# shellcheck source=bin/old-names.sh
source "$here/bin/old-names.sh"
repo_url=${releases_url%/releases}
export GH_REPO="${GH_REPO:-${repo_url#https://github.com/}}"

die() { echo "release: $*" >&2; exit 1; }
usage() { sed -n '5,9s/^# *//p' "$0" >&2; exit 2; }

# last_release: the highest version released so far, or nothing. Not from the tags: one whose
# checks failed was never released, so what it had is still new.
last_release() {
  local tags
  tags=$(gh release list --exclude-drafts --exclude-pre-releases --limit 1000 --json tagName --jq '.[].tagName') \
    || die "couldn't ask GitHub for the releases"
  grep -E "$version_pattern" <<<"$tags" | sort -t. -k1.2,1n -k2,2n -k3,3n | tail -n 1 || true
}

# higher <tag> <tag>: is the first the higher version?
higher() {
  local a b i
  IFS=. read -r -a a <<<"${1#v}"
  IFS=. read -r -a b <<<"${2#v}"
  for i in 0 1 2; do
    (( a[i] == b[i] )) || { (( a[i] > b[i] )); return; }
  done
  return 1
}

# Needs the whole history, and origin/main.
check() {
  local tag=$1 commit last shown
  [[ $tag =~ $version_pattern ]] || die "$tag isn't a version: it must be like v0.1.0"
  commit=$(git rev-parse --verify --quiet "refs/tags/$tag^{commit}") || die "there is no tag $tag here"
  # main itself, commit by commit: one inside a merged branch never was what main had.
  grep -qx "$commit" <<<"$(git rev-list --first-parent origin/main)" \
    || die "$tag is at ${commit:0:7}, which isn't on main: tag a commit of main"
  # What herdr's marketplace shows, and herdr itself.
  shown=$(git show "$commit:herdr-plugin.toml" 2>/dev/null | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1) || true  # one from before there was a plugin has none
  [[ $shown == "${tag#v}" ]] || die "herdr-plugin.toml says version ${shown:-nothing} at ${commit:0:7}: change it to ${tag#v} on main first"
  last=$(last_release) || exit 1
  [[ $tag != "$last" ]] || die "$tag is released already"
  [[ -z $last ]] || higher "$tag" "$last" || die "$tag must be higher than the last release, $last"
  echo "$tag is at ${commit:0:7} on main, after ${last:-no release yet}"
}

# notes <tag> <commit>
notes() {
  local tag=$1 commit=$2 last range main_line added="" fixed="" other="" update=heel
  # || exit: inside $(notes), a failure alone doesn't stop it.
  local hash parents subject body title ref line kind breaking
  local typed='^([a-z]+)(\([^)]*\))?(!?): *(.+)$'
  local merge='^Merge pull request #([0-9]+) from [^/]+/(.+)$'
  local squash='^(.+) \(#([0-9]+)\)$'
  last=$(last_release) || exit 1
  if [[ -n $last ]]; then
    git rev-parse --verify --quiet "refs/tags/$last^{commit}" >/dev/null || die "the tag of the last release, $last, isn't here: git fetch --tags"
    range="refs/tags/$last..$commit"
  else range=$commit; fi
  main_line=$(git rev-list --first-parent "$range") || exit 1
  while IFS=$'\x1f' read -r -d '' hash parents subject body; do
    if [[ $subject =~ $merge ]]; then
      ref="#${BASH_REMATCH[1]}"
      title=${BASH_REMATCH[2]}  # the branch, if the merge doesn't have the title
      while IFS= read -r line; do [[ -z ${line// /} ]] || { title=$line; break; }; done <<<"$body"
    elif [[ $parents == *" "* || $main_line != *"$hash"* ]]; then continue  # a part of a pull request
    elif [[ $subject =~ $squash ]]; then title=${BASH_REMATCH[1]} ref="#${BASH_REMATCH[2]}"
    else title=$subject ref=${hash:0:7}; fi  # straight to main
    title=$(harmless "$(new_words "$title")")
    kind="" breaking=""
    if [[ $title =~ $typed ]]; then
      kind=${BASH_REMATCH[1]} title=${BASH_REMATCH[4]}
      # Before the first release there was nothing to break.
      if [[ -n ${BASH_REMATCH[3]} && -n $last ]]; then breaking="**Breaking:** "; fi
    fi
    line="- $breaking$(capital "$title") ($ref)"$'\n'
    case $kind in
      feat) added+=$line ;;
      fix) fixed+=$line ;;
      *) other+=$line ;;
    esac
  done < <(git log -z --format='%H%x1f%P%x1f%s%x1f%b' "$range")
  [[ -n $added$fixed$other ]] || die "nothing was merged since $last"

  if [[ -z $last ]]; then
    cat <<END
The first version of Heel. You talk to one coordinator per project, also from your phone. It gives each topic a lead in its own git worktree, checks what they finish, and brings you only what needs you. All of them run in [herdr](https://herdr.dev/tui/).

Below is everything since the project began, newest first. Some of it was renamed or replaced later on: the [README]($repo_url/blob/$tag/README.md) says how it works now.

END
  fi
  section Added "$added"
  section Fixed "$fixed"
  section Other "$other"
  echo "## Get it"
  echo
  # With the command that the last release has.
  [[ -z $last ]] || git cat-file -e "refs/tags/$last:bin/heel" 2>/dev/null || update=${old_commands[0]}
  echo "To update, in a terminal: \`$update update\`. New here? See [how to install it]($repo_url/blob/$tag/README.md#install)."
  echo
  echo "The program that reads the settings and draws the panes comes by itself. This version's is [panes-$program_key]($releases_url/tag/panes-$program_key)."
  echo
  if [[ -n $last ]]; then echo "Every change: [$last to $tag]($repo_url/compare/$last...$tag)"
  else echo "Every change: [the commits up to $tag]($repo_url/commits/$tag)"; fi
}
# harmless <title>: shown as it was written. GitHub would notify the person of an @name, so an
# invisible character comes after the @, and would take <name> for HTML, and leave it out. In
# `code` it does neither, and would show what is added, so that stays as it is, unless its
# backticks are doubled or escaped: then it isn't sure what is code.
harmless() {
  awk -F'`' '{
    sure = !/``|\\`/
    for (i = 1; i <= NF; i++) {
      # Every second part is code, but not after a last backtick without a partner.
      if (!sure || i % 2 || i == NF) { gsub(/@/, "@\\&#8203;", $i); gsub(/</, "\\<", $i) }
      printf "%s%s", (i > 1 ? "`" : ""), $i
    }
  }' <<<"$1"
}
# capital <title>: with a capital, unless it starts with a name such as start-lead.sh or heel-watch.
capital() {
  local first=${1%% *}
  if [[ $first =~ ^[a-z]+(-[a-z]+)*[,:]?$ && ! $first =~ ^(heel|coord|herdr|gh)- ]]; then printf '%s%s' "$(printf '%s' "${1:0:1}" | tr '[:lower:]' '[:upper:]')" "${1:1}"
  else printf '%s' "$1"; fi
}
section() { [[ -z $2 ]] || printf '## %s\n\n%s\n' "$1" "$2"; }

# The panes' program is published when a change of its sources comes to main, by panes.yml, which
# may still be at it. Without it, the version would install without its panes.
wait_for_panes() {
  local tries=${HEEL_PANES_TRIES:-40}
  until gh release view "panes-$program_key" >/dev/null 2>&1; do
    tries=$((tries - 1))
    (( tries > 0 )) || die "the panes' program of this version, panes-$program_key, isn't published: see the workflow panes. Once it is, run this one again"
    echo "waiting for panes-$program_key"
    sleep 30
  done
}

# Linux builds the Mac programs, and can't start them. Apple silicon starts both kinds.
start() {
  local temp name
  [[ $(uname -s)-$(uname -m) == Darwin-arm64 ]] || die "start needs a Mac with Apple silicon"
  wait_for_panes
  temp=$(mktemp -d)
  gh release download "panes-$program_key" --dir "$temp" --pattern 'heel-panes-macos-*' --pattern SHA256SUMS
  for name in heel-panes-macos-arm64 heel-panes-macos-x86_64; do
    (cd "$temp" && grep " $name\$" SHA256SUMS | shasum -a 256 -c -) || die "$name of panes-$program_key isn't the one that was built"
    chmod 755 "$temp/$name"
    "$temp/$name" theme >/dev/null || die "$name of panes-$program_key doesn't start"
    echo "$name starts"
  done
  rm -rf "$temp"
}

publish() {
  local tag=$1 commit text
  check "$tag"
  commit=$(git rev-parse "refs/tags/$tag^{commit}")
  [[ $(git rev-parse HEAD) == "$commit" ]] || die "$tag isn't what is checked out here"
  wait_for_panes
  text=$(notes "$tag" "$commit")
  # The checks ran on this commit: a tag moved since then would release another.
  [[ $(gh api "repos/$GH_REPO/commits/$tag" --jq .sha) == "$commit" ]] || die "$tag was moved meanwhile"
  gh release create "$tag" --verify-tag --latest --title "Heel ${tag#v}" --notes "$text"
}

case ${1:-}:$# in
  check:2) check "$2" ;;
  notes:2|notes:3)
    [[ $2 =~ $version_pattern ]] || die "$2 isn't a version: it must be like v0.1.0"
    commit=$(git rev-parse --verify --quiet "${3:-HEAD}^{commit}") || die "there is no commit $3 here"
    notes "$2" "$commit" ;;
  start:1) start ;;
  publish:2) publish "$2" ;;
  *) usage ;;
esac
