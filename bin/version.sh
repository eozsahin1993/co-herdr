# shellcheck shell=bash
# Sourced by bin/heel, and by install.sh where it has no program: which version of Heel a clone is at, and moving it to
# another one. A clone follows one of two things, and which one shows in what it has checked out:
#   the releases   a version's tag, such as v0.1.0, with no branch
#   main           the branch main, for work on Heel itself
releases_url="https://github.com/eozsahin1993/herdr-heel/releases"
builds_url="https://api.github.com/repos/eozsahin1993/herdr-heel/actions/workflows/panes.yml/runs?branch=main&per_page=50"
version_pattern='^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'

# is_clone <folder>: a git clone of its own, not a plain copy that sits in some other repo.
is_clone() {
  local top
  top=$(git -C "$1" rev-parse --show-toplevel 2>/dev/null) && [[ $top -ef $1 ]]
}
# branch_of <clone>: empty without one, as on a release.
branch_of() { git -C "$1" symbolic-ref --quiet --short HEAD || true; }
# version_tag <clone>: the version that is checked out, exactly. Empty if it's none.
version_tag() {
  git -C "$1" tag --points-at HEAD --sort=-version:refname | grep -E "$version_pattern" | head -n 1 || true
}
has_changes() { [[ -n $(git --no-optional-locks -C "$1" status --porcelain --untracked-files=no) ]]; }

# version_of <clone>: what `heel --version` says of it.
version_of() {
  local tag commit branch since text
  if ! is_clone "$1"; then echo "Heel, version unknown: $1 isn't a git clone"; return; fi
  tag=$(version_tag "$1")
  if [[ -n $tag ]]; then text="Heel ${tag#v}"
  else
    commit=$(git -C "$1" rev-parse --short HEAD)
    branch=$(branch_of "$1")
    tag=$(git -C "$1" describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' --exclude '*-*' 2>/dev/null || true)
    if [[ -n $tag ]]; then
      since=$(git -C "$1" rev-list --count "$tag..HEAD")
      text="Heel ${tag#v} and $since commit$([[ $since == 1 ]] || echo s) since"
    else text="Heel, no release yet"; fi
    text+=" ($commit${branch:+ on $branch})"
  fi
  if has_changes "$1"; then text+=", with changes of your own"; fi
  echo "$text"
}

# latest_release: the tag of the latest one, or nothing if there is none. Fails if GitHub can't be
# asked. Not from the tags: one whose checks failed has no release. GitHub leaves out prereleases
# here, so the panes' programs (panes-<key>) never count.
latest_release() {
  local url tag
  url=$(curl -fsSIL --retry 2 --connect-timeout 10 --max-time 30 -o /dev/null -w '%{url_effective}' "$releases_url/latest" 2>/dev/null) || return 1
  tag=${url##*/tag/}
  [[ ! $tag =~ $version_pattern ]] || echo "$tag"
}

# get_release <clone> <tag>, and to_release: check that release out.
# Forced: that tag is what GitHub released, whatever this clone has under the name.
get_release() { git -C "$1" fetch --quiet --force origin "refs/tags/$2:refs/tags/$2"; }
to_release() { get_release "$1" "$2" && git -C "$1" -c advice.detachedHead=false checkout --quiet --detach "refs/tags/$2"; }

# program_first <clone> <version>: gets that version's program before the clone is at it, as its settings can't be read
# without, and the scripts that have moved into it can't run. Fails, and says why, if there is none: with 4 if it isn't published
# yet. A machine that never gets a ready-made one doesn't wait for it.
program_first() (
  bin="$1/dashboard/bin"
  [[ $(git -C "$1" rev-parse HEAD) != $(git -C "$1" rev-parse "$2^{commit}") ]] || exit 0
  mkdir -p "$bin" 2>/dev/null && temp=$(mktemp -d "$bin/next.XXXXXX") || exit 0
  trap 'rm -rf "$temp"' EXIT
  # Through a file: tar can end before git has written all, and into a pipe git would fail then, without a word.
  git -C "$1" archive "$2" dashboard agents >"$temp/version.tar" && tar -xf "$temp/version.tar" -C "$temp" || exit 1
  [[ -e $temp/dashboard/settings-program.sh ]] || exit 0  # a version from before
  # shellcheck source=dashboard/binary.sh
  source "$temp/dashboard/binary.sh"
  [[ ! -x $bin/${program##*/} ]] || exit 0
  status=0
  told=$(HEEL_RAN="heel update" "$temp/dashboard/fetch.sh" 2>&1) || status=$?
  case $status in
    0) mv -f "$program" "$bin/" ;;
    3) ;;
    *) grep '^missing' <<<"$told" >&2 || printf '%s\n' "$told" >&2; exit "$status" ;;
  esac
)

# newest_ready <clone>: prints the newest commit of main that has its program, and gets that. In the minutes after a merge that is
# one before the last, and at the least the one that is checked out. It never goes back: not from there, and not on a main that is
# further, as after a `git pull`. Fails, and says why, if there is none, as from a branch of one's own: with 4 if none is
# published yet, and then it prints why in place of the commit, as that can change within a moment.
newest_ready() {
  local commits commit told status sources asked=" " why="" main_here=refs/heads/main not=(--not HEAD)
  if ! git -C "$1" show-ref --quiet --verify "$main_here" || git -C "$1" merge-base --is-ancestor "$main_here" HEAD; then main_here=""
  else not+=("$main_here^@"); fi
  commits=$(git -C "$1" rev-list --first-parent origin/main "${not[@]}") || return 1
  [[ -n $commits ]] || commits=$(git -C "$1" rev-parse origin/main) || return 1  # HEAD has all of it, as a branch of one's own can
  for commit in $commits; do
    # With the same files as one that has none, it has none either.
    sources=$(git -C "$1" rev-parse "$commit:dashboard" "$commit:agents" 2>/dev/null | paste -sd + -)
    [[ $asked != *" $sources "* ]] || continue
    asked+="$sources "
    status=0; told=$(program_first "$1" "$commit" 2>&1) || status=$?
    case $status in
      0) echo "$commit"; return ;;
      4) why=${why:-$told} ;;
      *) printf '%s\n' "$told" >&2; return 1 ;;
    esac
  done
  if [[ -z $main_here ]] && git -C "$1" merge-base --is-ancestor HEAD origin/main; then git -C "$1" rev-parse HEAD; return; fi
  printf '%s\n' "$why"
  return 4
}

# build_after <clone> <commit>: how it stands with the programs of what main has since that commit, which has none yet: `builds`
# while GitHub works at one, `failed`, or `none`. Nothing if GitHub doesn't say.
build_after() {
  local runs commits
  # Without a second try: it would begin the 15 seconds anew, for a sentence that is only a bit less exact without this.
  runs=$(curl -fsSL --connect-timeout 5 --max-time 15 "$builds_url" 2>/dev/null) || return 0
  commits=$(git -C "$1" rev-list --first-parent "$2..origin/main") || return 0
  [[ -n $commits ]] || commits=$(git -C "$1" rev-parse origin/main) || return 0  # that commit has all of it
  jq -r --arg commits "$commits" '($commits | split("\n")) as $new | [.workflow_runs[] | select(.head_sha as $its | $new | index($its))] |
    if any(.[]; .status != "completed") then "builds" elif any(.[]; .conclusion != "success" and .conclusion != "skipped") then "failed"
    else "none" end' \
    <<<"$runs" 2>/dev/null || true
}

# update <clone> [--release|--main]: `heel update`. Needs die() and wrong().
update() {
  local clone=$1 follow=${2:-} branch before now tag to="" coming="" how="" why="" status=0 installed=0
  [[ -z $follow || $follow == --release || $follow == --main ]] || wrong update "update doesn't know $follow"
  [[ $# -le 2 ]] || wrong update "update takes one flag, not also $3"
  is_clone "$clone" || die "$clone isn't a git clone, so it can't be updated: install Heel again, with git clone"
  branch=$(branch_of "$clone")
  if [[ -z $follow ]]; then
    if [[ $branch == main ]]; then follow=--main
    elif [[ -z $branch && -n $(version_tag "$clone") ]]; then follow=--release
    else die "$clone is on ${branch:-a commit that is no release}, so nothing was changed. To follow the releases: heel update --release. To follow main: heel update --main"; fi
  fi
  ! has_changes "$clone" || die "$clone has changes of your own, so nothing was changed. Commit them or undo them first: git -C $clone status"
  [[ -n $branch || -n $(git -C "$clone" for-each-ref --count=1 --contains HEAD) ]] \
    || die "$clone has commits that are on no branch, so nothing was changed. Give them one first: git -C $clone branch <name>"
  before=$(version_of "$clone")
  local no_program="the new version can't read your settings without its program, so nothing was changed: see above"
  if [[ $follow == --main ]]; then
    # Not `git pull origin main`: that leaves the new versions' tags behind.
    git -C "$clone" fetch --quiet origin || die "couldn't update main in $clone: see above"
    to=$(newest_ready "$clone") || status=$?
    if [[ $status == 4 ]]; then why=$to; to=""; fi
    if [[ $status == 4 || $status == 0 && $to != $(git -C "$clone" rev-parse origin/main) ]]; then
      how=$(build_after "$clone" "${to:-HEAD}")
      # The build may have ended since the look for its program: then that is there now.
      if [[ $how == none || $how == failed ]]; then
        if now=$(newest_ready "$clone" 2>/dev/null); then status=0; to=$now
        else [[ $? == 4 ]] || how=""; fi  # it's there now, but can't be had: the next time will tell
      fi
    fi
    if [[ $status != 0 ]]; then
      [[ -z $why ]] || printf '%s\n' "$why" >&2
      case $how in
        failed) die "$no_program. GitHub couldn't build it, so that takes another change of main" ;;
        none) die "$no_program. GitHub isn't building it" ;;
        *) die "$no_program. Try again in some minutes" ;;
      esac
    fi
    # Without a main here, git would make one at origin/main.
    git -C "$clone" show-ref --quiet --verify refs/heads/main || git -C "$clone" branch --quiet main "$to"
    [[ $branch == main ]] || git -C "$clone" checkout --quiet main || die "couldn't switch $clone to main"
    git -C "$clone" merge --quiet --ff-only "$to" || die "couldn't update main in $clone: see above"
  else
    tag=$(latest_release) || die "couldn't ask GitHub for the latest release: are you online?"
    [[ -n $tag ]] || die "there is no release yet, so nothing was changed"
    get_release "$clone" "$tag" || die "couldn't switch $clone to $tag: see above"
    program_first "$clone" "refs/tags/$tag" || die "$no_program. Try again in some minutes"
    to_release "$clone" "$tag" || die "couldn't switch $clone to $tag: see above"
  fi
  # What is already right isn't worth a line. Of the new version, as the links may have changed.
  # --main: without it, a first install would go to the latest release. If it can't, as without its program, it has said why. The clone
  # is at the new version all the same.
  { if [[ $follow == --main ]]; then "$clone/install.sh" --main; else "$clone/install.sh"; fi | sed '/^ok  /d'; } || installed=$?
  now=$(version_of "$clone")
  if [[ -n $to && $to != $(git -C "$clone" rev-parse origin/main) ]]; then
    case $how in
      builds) coming="A newer one is still being built: run heel update again in a few minutes to get it" ;;
      failed) coming="There is a newer one, but GitHub couldn't build its program. heel update gets the next one that has one" ;;
      none) coming="There is a newer one, but it has no program, and GitHub isn't building one. heel update gets the next one that has one" ;;
      *) coming="There is a newer one, but its program isn't there yet: run heel update again in a few minutes" ;;
    esac
  fi
  if [[ $now == "$before" ]]; then
    if [[ -n $coming ]]; then echo "still at $before. $coming"; else echo "up to date: $before"; fi
  else
    echo "updated to $now, from: $before${coming:+. $coming}"
    [[ $follow == --main ]] || echo "what's new: $releases_url/tag/$tag"
  fi
  [[ $installed == 0 ]] || die "linking it in didn't work: see above. Once that's sorted out, run heel update again"
}
