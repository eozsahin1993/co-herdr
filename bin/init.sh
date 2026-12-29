# shellcheck shell=bash disable=SC2154  # some variables are bin/heel's
# Sourced by bin/heel for `heel init`: what has to be there before a coordinator can start, in any
# terminal, also outside herdr. What only the user may do, such as logging in or trusting a folder, is
# asked by the program it belongs to, and answered by them. In what isn't a terminal, as when Claude
# runs /heel, nothing is asked: then what is missing stops the start, or is said.
typed=false
if [[ -t 0 && -t 1 ]]; then typed=true; fi

# busy <what>: shows in a terminal that this is at work, until calm. get.sh has the same, as it runs alone.
spinner=""
busy() {
  $typed || return 0
  (
    trap 'exit 0' TERM
    while kill -0 $$ 2>/dev/null; do
      for sign in ⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏; do printf '\r\033[K%s %s' "$sign" "$1"; sleep 0.1; done
    done
  ) &
  spinner=$!
}
calm() {
  [[ -n $spinner ]] || return 0
  kill "$spinner" 2>/dev/null || true
  wait "$spinner" 2>/dev/null || true
  spinner=""
  printf '\r\033[K'
}
interrupted() { calm; printf '\nStopped. Run the same command again, and it goes on from there.\n' >&2; exit 130; }
# ok <what>: it's done. Only for someone who watches.
ok() {
  calm
  $typed || return 0
  printf '✓ %s\n' "$1"
}

# check_project: stops where no coordinator can work: in $dir, a repository unless $no_repo.
check_project() {
  local tool
  # As Claude Code notes it down: without links, and spelled as it is, where the disk ignores upper and lower case.
  real_dir=$(cd "$dir" && env pwd -P) || die "can't open $dir"
  [[ ! $dir -ef $HOME && $dir != / ]] \
    || die "$dir isn't a project, so nothing was started. Go to your project's folder first, or name it: heel init ~/code/website"
  for tool in herdr jq git "$agent_kind"; do
    command -v "$tool" >/dev/null || die "$tool isn't installed, so nothing was started. See https://github.com/eozsahin1993/herdr-heel#install"
  done
  $no_repo || git -C "$dir" rev-parse --quiet --verify 'HEAD^{commit}' >/dev/null \
    || die "the repository in $dir has no commit yet, and the coordinator's worktree needs one, so nothing was started. Commit something, then run this again"
}

# meet_agent: Claude Code's own questions, where it hasn't been used yet: its login, and whether
# the user trusts this folder. Worktrees of a repository go by the answer for its main checkout.
meet_agent() {
  $typed || return 0
  if ! agent_logged_out && agent_knows_folder "$real_dir"; then return 0; fi
  agent_meet "$real_dir" || die "nothing was started: $agent_name needs an answer to that first. To answer it after all, run this again"
  ok "$agent_name knows the project"
}

# github_host: the host of the project's repository, or nothing.
github_host() {
  local url host
  url=$(git -C "$dir" remote get-url origin 2>/dev/null) || return 0
  case $url in
    *://*) host=${url#*://}; host=${host%%/*}; host=${host##*@}; host=${host%%:*} ;;
    /* | .*) return 0 ;;
    *:*) host=${url%%:*}; host=${host##*@} ;;
    *) return 0 ;;
  esac
  # Names that people give it in their ssh config, for a second account.
  case $host in github.com-* | github-* | ssh.github.com) host=github.com ;; esac
  echo "$host"
}
# meet_github: GitHub's own login, if there is none yet. The coordinator starts without it too.
meet_github() {
  local host url args=()
  if ! $typed || $no_repo; then return 0; fi
  host=$(github_host)
  if [[ -z $host ]]; then echo "This project isn't on GitHub yet. Pull requests and CI need it there."; return; fi
  if ! command -v gh >/dev/null; then echo "gh isn't installed, and pull requests go through it. See https://github.com/eozsahin1993/herdr-heel#install"; return; fi
  # Not gh auth status: that asks GitHub, and fails without a network too.
  if gh auth token --hostname "$host" >/dev/null 2>&1; then return 0; fi
  if [[ $host != github.com && $host != *.ghe.com ]]; then
    echo "The project is on $host. If that's a GitHub of your own, pull requests need you to log in to it: gh auth login --hostname $host"; return
  fi
  url=$(git -C "$dir" remote get-url origin)
  args=(--hostname "$host" --web)
  if [[ $url == http* ]]; then args+=(--git-protocol https)
  else
    args+=(--git-protocol ssh)  # this project's key works already
    if gh auth login --help 2>/dev/null | grep -e --skip-ssh-key >/dev/null; then args+=(--skip-ssh-key); fi
  fi
  printf "\nYou aren't logged in to GitHub yet, and pull requests go through your account. This is GitHub's own login.\n\n"
  if gh auth login "${args[@]}"; then echo; ok "GitHub"
  else printf "\nGoing on without it. The coordinator can't open pull requests until you run: gh auth login\n"; fi
}

# apart <command>...: runs it in the background, in a session of its own: neither Ctrl-C here nor closing the terminal is
# meant for it, and nothing of it holds on to this terminal. A Mac has no setsid, but Perl.
apart() {
  local way=(nohup)
  if command -v setsid >/dev/null; then way=(setsid)
  elif command -v perl >/dev/null; then way=(perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV or exit 1'); fi
  trap '' HUP  # the terminal may close before it's in that session
  (cd "$HOME" && exec "${way[@]}" "$@") </dev/null >/dev/null 2>&1 &
  trap - HUP
}

# start_herdr: herdr in the background, unless it runs. It goes on when this terminal closes.
started_herdr=false
start_herdr() {
  if [[ ${HERDR_ENV:-} == 1 ]] || herdr workspace list >/dev/null 2>&1; then return 0; fi
  busy "starting herdr"
  apart herdr server
  started_herdr=true
  for _ in {1..60}; do
    if herdr workspace list >/dev/null 2>&1; then ok "herdr is running"; return 0; fi
    sleep 0.25
  done
  die "herdr didn't start, so nothing else was. Try it by itself: herdr"
}

# ask_to_start: before the first start in a project, where the table below doesn't ask: whoever pressed the key in herdr
# may have meant another project.
ask_to_start() {
  local answer yes=y choice="[Y/n]" what="It gets a branch and a folder of its own, and changes nothing in yours."
  if $no_repo; then yes=n choice="[y/N]" what="This folder has no repository, so it would work in the folder itself."; fi
  printf 'There is no coordinator for %s yet. %s\n\nStart one? %s ' "$(basename "$dir")" "$what" "$choice"
  read -r answer || answer=n
  echo
  case ${answer:-$yes} in [yY] | [yY][eE][sS]) ;; *) echo "Nothing was started."; return 1 ;; esac
}
# has_first_look: whether the table below is for this project.
has_first_look() {
  local file files
  if ! $typed || [[ -n ${set_here:-} || ! -x $settings_sh ]]; then return 1; fi
  files=$("$settings_sh" --project "$project" files) || die "can't read the settings of $project, so nothing was started"
  while IFS= read -r file; do
    if [[ $file == */projects/"$project".md && -e $file ]]; then return 1; fi
  done <<<"$files"
}

# first_look: the settings, as a table to change them in, before the first coordinator of a project starts.
# Enter starts with what it shows. Not for who gave some in the command, or has set some for this project.
first_look() {
  local status=0 in_window=false
  has_first_look || return 0
  [[ -z ${HERDR_PLUGIN_ENTRYPOINT_ID:-} ]] || in_window=true  # as heel open runs this, for the key in herdr
  busy "the settings"
  "$dashboard/fetch.sh" >/dev/null 2>&1 || status=1  # the program that shows them, if it isn't there
  calm
  trap : INT  # Ctrl-C is for the table then, and it says so in its exit status
  [[ $status -ne 0 ]] || (cd "$dir" && "$self" settings --start) 2>/dev/null || status=$?
  trap interrupted INT
  case $status in
    0) ok "the settings" ;;
    1|2) echo "The table of the settings can't be shown now, so what is set counts, or else the defaults. To see them later: heel settings"
      if $in_window && ! $no_repo && ! ask_to_start; then exit 0; fi ;;
    *)
      if $in_window; then exit 0; fi  # it closes, and there is no command to run again
      if $started_herdr; then herdr server stop >/dev/null 2>&1 || true; fi
      printf 'Nothing was started. To start it after all, run the same command again.\n' >&2; exit 1 ;;
  esac
}

# finish_start: what a coordinator that is back still lacks if its start was stopped halfway: the
# panes beside it, and its first message. herdr goes on starting Claude after a Ctrl-C here.
finish_start() {
  local ws folder turns
  IFS='|' read -r ws turns folder < <(herdr agent get "$coord" 2>/dev/null | jq -r '.result.agent | "\(.workspace_id)|\(.completion_seq // "")|\(.cwd)"') || return 0
  if [[ -x $dashboard/open.sh ]]; then HERDR_WORKSPACE_ID=$ws "$dashboard/open.sh" >/dev/null 2>&1 || true; fi
  # Only one that nobody has spoken to: herdr has seen no turn of it, and there is no conversation either.
  if [[ -n $turns || -n $(agent_latest "$folder" "$coord") ]]; then return 0; fi
  herdr agent wait "$coord" --until idle --timeout 60000 >/dev/null 2>&1 || true
  send_prompt "$coord" "$first_prompt"
}

# general_is_back: whether there is a general session, once one whose start was stopped halfway, or that
# lost its Claude, is brought back.
general_is_back() {
  if herdr agent get "$gname" >/dev/null 2>&1; then return 0; fi
  if ! $no_repo && ! git -C "$dir" show-ref --verify --quiet "refs/heads/$gname"; then return 1; fi
  HERDR_ENV=1 "$self" resume "$gname" --fresh >/dev/null 2>&1 || ! $no_repo
}

# go_there: to the coordinator, for whoever typed this.
go_there() {
  $typed || { [[ ${HERDR_ENV:-} == 1 ]] || echo "To see it, open herdr in a terminal: herdr"; return 0; }
  herdr agent focus "$coord" >/dev/null 2>&1 || true
  [[ ${HERDR_ENV:-} != 1 ]] || return 0
  printf '\nOpening herdr. To leave: ctrl+b, then q. Everything keeps running, and herdr brings you back.\n'
  sleep 2  # to read that
  exec herdr
}
