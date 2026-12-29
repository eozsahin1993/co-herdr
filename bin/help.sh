# shellcheck shell=bash
# Sourced by bin/heel: what `heel help` and `heel help <command>` say, and what a mistake gets.
# These are the only texts about the commands and their flags. tests/test-help.sh checks that
# every command and flag is here, that no line is over 80 columns, and that docs/commands.md
# shows the same list.

# A line that starts with "# " is a heading, and is shown without that.

help_list() { cat <<'TEXT'
heel: start and watch Heel's Claude sessions

# Start
  heel init            set up this project: coordinator and general session
  heel <name>          start only a coordinator, with a name you pick
  heel open            go to this project's coordinator, or start it
  heel resume          bring them back after a restart of herdr

# Watch
  heel report          your topics, and where each one stands, until Ctrl-C
  heel usage           your plan's limits, and today's tokens, until Ctrl-C
  heel layout          open these two in panes beside the coordinator

# Heel itself
  heel settings        see and change what is set, for one project or for all
  heel key             a key in herdr for heel open
  heel sidebar         give herdr itself a calmer look
  heel bar             print the plan limits once: herdr's own bar runs this
  heel update          get the latest version
  heel uninstall       take Heel away, and leave your settings and work
  heel --version       say which version this is
  heel help <command>  one command and its flags: heel help init, heel help name

In Claude, type /heel to start or bring back the coordinator of a project.
TEXT
}

# The flags that `heel init` and `heel <name>` share.
help_settings() { cat <<'TEXT'

# Settings of this project alone, each with a value
  --review            how much is reviewed: skim (default), thorough or none
  --merge             who merges: you (default), or coordinator
  --prs               pull requests: single (default), or stacked small ones
  --permissions       auto (default), manual to approve each step, acceptEdits
  --busy-at-once      how many leads and workers may work at the same time, or
                      none for no limit (default)
  --coordinator-model the coordinator's model and, after it, the effort: such
                      as sonnet or 'opus xhigh', or 'default xhigh' for an
                      effort alone. By default, Claude Code's own default
  --lead-model        the same for the leads, or auto: picked for each topic
  --worker-model      the same for their workers, or auto
  --compact-at        the tokens at which its chat is summarized, from 100k.
                      By default, your own /autocompact decides
  --animations        whether the report and usage move: on (default) or off
  --message-color     the background of your messages: off (default), theme,
                      blue, teal, purple, amber, or one of these with -light

Without a flag, what you set before counts, or else the default.
To see or change them later: heel settings
TEXT
}

help_init() { cat <<'TEXT'
heel init [dir] [flags]

Sets up the project you're in: a coordinator named after it, with the report and
usage beside it, and a general session for questions.
dir is optional: the project's folder, if you're not in it.

It works in any terminal: it starts herdr if need be, and opens it at the
coordinator. The first time, Claude Code and GitHub may ask you to log in, and
Claude Code whether you trust the folder. Then you see the settings: Enter
starts with them. Typed again, it brings back what it started.

# Flags
  --no-general        only the coordinator
  --no-repo           work in the folder itself. A folder without a repository
                      gets this by itself
TEXT
help_settings; }

help_name() { cat <<'TEXT'
heel <name> [dir] [flags]

Starts only a coordinator, for the project you're in. It has that name on your
phone, and is <name>-coord in herdr.
dir is optional: the project's folder, if you're not in it.
For example: heel web ~/code/website --review thorough

# Flags
  --no-repo           work in the folder itself: for one without a repository
TEXT
help_settings; }

help_open() { cat <<'TEXT'
heel open [dir]

Goes to the coordinator of the project you're in. If it was closed or herdr has
restarted, it's brought back first. If there is none yet, it asks whether to
start one. The key of heel key does the same.
dir is optional: the project's folder, if you're not in it.
It has no flags.
TEXT
}

help_resume() { cat <<'TEXT'
heel resume [name] [flags]

Brings coordinators and general sessions back after a restart of herdr, each
with its conversation: all that need it. Typed where one ran, as after /exit,
it comes back in that pane.
name is optional: only the one of that name, or those of that project.
Mostly they come back by themselves, and this has nothing left to do. With the
setting Resume off it's always by hand.

# Flags
  --fresh             start a new conversation if there is none to continue.
                      Needs a name
  --after-restart     what Heel's plugin runs: wait until herdr has started
                      them, and see to those that aren't complete. It leaves
                      out those that had been ended, and projects with the
                      setting Resume off
TEXT
}

help_report() { cat <<'TEXT'
heel report [flags]

Shows the topics of this folder's project and where each one stands, live. It
takes over this terminal until you press Ctrl-C.
To have it in a pane of its own beside the coordinator: heel layout

# Flags
  --once              print it once, and leave the terminal free
  --no-repo           for a coordinator without a repository. Beside one, that
                      goes by itself
TEXT
}

help_usage() { cat <<'TEXT'
heel usage [flags]

Shows the limits of your Claude plan and the tokens each topic used today, live.
It takes over this terminal until you press Ctrl-C.
To have it in a pane of its own beside the coordinator: heel layout

# Flags
  --once              print it once, and leave the terminal free
  --no-repo           for a coordinator without a repository. Beside one, that
                      goes by itself
TEXT
}

help_layout() { cat <<'TEXT'
heel layout [report|usage]

Opens the report and usage in panes of their own beside the coordinator, where
they are missing. Run it in the coordinator's workspace in herdr, or in the
coordinator's folder.
report or usage is optional: only that one.
It has no flags.
TEXT
}

help_settings_shown() { cat <<'TEXT'
heel settings [flags]

Shows what is set for the project in this folder, and whether that is from this
project, for all your projects or the default. Your own rules are below it.
Choose a row and flip its value: it's saved at once. Tab goes between this
project and all projects, u takes the last change back, and q is done.
Outside a project, it's about all of them.

# Flags
  --once              print them once, and leave the terminal free. Into a file
                      or another command, that goes by itself
TEXT
}

help_sidebar() { cat <<'TEXT'
heel sidebar [--write]

Shows the lines for herdr's config that give it a calmer look: only names in the
sidebar, and the plan limits at the right of the tabs. It changes nothing.

# Flags
  --write             add them. The old config is kept beside it
TEXT
}

help_key() { cat <<'TEXT'
heel key [flags]

Shows the lines for herdr's config that give you a key for heel open: ctrl+b,
then shift+c. It changes nothing.

# Flags
  --write             add them. The old config is kept beside it
  --remove            take them out again
  --ask               ask first, and only once: what the installer runs
  --words             only say which key, if there is one
TEXT
}

help_bar() { cat <<'TEXT'
heel bar

Prints the plan limits in one line. herdr's own bar runs it every few seconds,
once heel sidebar has set that up. You don't need to type it.
It has no flags.
TEXT
}

help_update() { cat <<'TEXT'
heel update [flags]

Gets the latest version: the latest release, or the latest main if that is what
your copy follows. It changes nothing if you changed files of Heel yourself.

# Flags
  --release           follow the releases from now on
  --main              follow main from now on, for work on Heel itself
TEXT
}

help_uninstall() { cat <<'TEXT'
heel uninstall [flags]

Takes Heel away: the command, the skills, the plugin and the key in herdr,
and its own folder, unless something in there may be yours. It says what, and
asks first.
Your settings stay, and so do your projects with their branches and worktrees.
It changes nothing while a coordinator still runs.

# Flags
  --yes               don't ask
TEXT
}

help_version() { cat <<'TEXT'
heel --version

Says which version of Heel this is.
It has no flags.
TEXT
}

help_help() { cat <<'TEXT'
heel help [command]

Lists the commands. command is optional: only that one, with its flags.
heel <command> --help shows the same.
For heel <name>, which starts a coordinator, it's: heel help name
TEXT
}

# in_color: colors the headings and what is typed, for a terminal, and not with NO_COLOR.
in_color() {
  if [[ -t 1 && -z ${NO_COLOR:-} && ${TERM:-dumb} != dumb ]]; then
    local e=$'\033'
    sed -E -e "1s/^(heel[^:]*)/${e}[1;36m\1${e}[0m/" -e "s/^# (.*)/${e}[1m\1${e}[0m/" \
      -e "s/^  (heel[^ ]*( [^ ]+)*)  /  ${e}[36m\1${e}[0m  /" -e "s/^  (--[^ ]+) /  ${e}[36m\1${e}[0m /"
  else sed 's/^# //'; fi
}

# show_help [<command>]
show_help() {
  local text
  case ${1:-} in
    "") text=help_list ;;
    init | name | open | resume | report | usage | layout | sidebar | key | bar | update | uninstall | help) text=help_$1 ;;
    "<name>") text=help_name ;;
    settings | config) text=help_settings_shown ;;
    --version | version) text=help_version ;;
    *) for_claude "$1"; wrong "" "there is no command $1" ;;
  esac
  "$text" | in_color
}

# wrong <command, or nothing> <what is wrong> [<exit status>]: one line, and where to read more.
wrong() { echo "heel: $2. See: heel help${1:+ $1}" >&2; exit "${3:-2}"; }
