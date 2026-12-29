# Commands

There are two: `/coh`, which you type in Claude, and `coh`, which you type in a terminal. `coh init` works in
any terminal. Resuming, opening panes and `/coh` need one inside herdr.

`coh help` lists what you can type in a terminal:

```
coh: start and watch co-herdr's Claude sessions

Start
  coh init            set up this project: coordinator and general session
  coh <name>          start only a coordinator, with a name you pick
  coh resume          bring them back after a restart of herdr

Watch, in this terminal until Ctrl-C
  coh report          your topics, and where each one stands
  coh usage           your plan's limits, and the tokens used today

Arrange
  coh layout          open report and usage in panes beside the coordinator
  coh sidebar         give herdr itself a calmer look
  coh bar             print the plan limits once: herdr's own bar runs this

co-herdr itself
  coh settings        see and change what is set, for one project or for all
  coh update          get the latest version
  coh --version       say which version this is
  coh help <command>  one command and its flags: coh help init, coh help name

In Claude, type /coh to start or bring back the coordinator of a project.
```

`coh help <command>`, or `coh <command> --help`, shows one command with a line for each of its flags. For `coh <name>`
that's `coh help name`.

`coh report` and `coh usage` take over the terminal you type them in, until you press Ctrl-C. To have them in panes of their
own beside the coordinator, type `coh layout`.

The two side by side:

| | `/coh` in Claude | `coh` in a terminal |
|---|---|---|
| **Start** a project's coordinator and general session | `/coh`, in a session in the project's folder | `coh init`, in the project's folder |
| **Go to it**, or start it | | `coh open`, or [the key](#the-key) in herdr |
| Start only a coordinator, with a name you pick | | `coh <name>`, in the project's folder |
| **Bring them back** after a restart of herdr | `/coh`: this project's coordinator | `coh resume`: all of them |
| **Report and usage** | `/coh report`, `/coh usage`: as a list, and [the pane](dashboard.md) opens again if it was closed | `coh report`, `coh usage`: live in this terminal, until Ctrl-C. `--once` prints it once |
| Open the closed panes beside a coordinator | `/coh report`, `/coh usage`: that one | `coh layout`: all of them |
| **Settings** | `/coh settings`: as a list, and [the table](settings.md#the-table) opens in a pane. Or say what you want changed | `coh settings`: the table, to change them. `--once` prints them. The flags of `coh init` and `coh <name>` set them too |
| **Start a lead** for a topic | `/coh kickoff <topic>`, in the coordinator | |
| **Clean up** topics | [`/coh cleanup`](#cleaning-up), in a lead or in the coordinator | |
| Have the coordinator do something itself | [`/coh yourself <task>`](#when-the-coordinator-should-do-it-itself) | |
| **Update** co-herdr | | `coh update` |
| See the version, or the commands and their flags | | `coh --version`, `coh help`, `coh help <command>` |
| Give herdr [a calmer look](dashboard.md#the-look-of-herdr-itself) | | `coh sidebar`; `coh bar` is the line that herdr's own bar runs |

## Starting a coordinator

```bash
coh init                                # the project you're in
coh init ~/code/website                 # one in another folder: website and website-general on your phone
coh init ~/code/website --no-general    # just the coordinator
coh web ~/code/website                  # a name you pick: web on your phone, web-coord in herdr
coh api ~/code/api --review thorough --merge coordinator
coh --no-repo desk ~/Desk               # one without a repository: research, ideas, odd jobs
```

`coh help init` and `coh help name` list the flags. They set the [settings](settings.md) of that project alone. A value that is
the same as for all your projects isn't kept there: the project then follows the shared one.

In herdr, `init` gives the coordinator and the general session a worktree each, labelled `coordinator` and `general`,
under the project. In a folder without a repository, both run in the folder itself, labelled `website-coord` and
`website-general`.

In a terminal outside herdr, `init` starts herdr if it isn't running, and opens it with the coordinator in front. What only you
can answer comes first: a login to Claude or GitHub if there is none, and whether Claude Code may work in this folder. Those are
their own questions, and without a yes to the last, nothing is started. The first time in a project you also see its
[settings](settings.md#the-table), unless you gave some in the command: Enter takes them as they are.

Type it again whenever you like: it brings back what it started, also if you stopped it halfway the first time. A coordinator
with a name you picked is another one, which `coh resume` brings back.

The coordinator starts to work by itself: it starts the hourly cleanup, picks up leads that are already there, and says hello. It
doesn't ask for settings: what you haven't set has a default.

`/coh` in Claude, in a session in herdr, runs `coh init` the first time. After that it brings the project's coordinator
back, also when its workspace was closed, or says where it already runs. Claude never runs `/coh` on its own.

### The key

In herdr, press ctrl+b, then shift+c, in any pane of a project. That goes to its coordinator. If none runs, a small window opens:
one that you had comes back, and a first one is started after you say yes. `coh open` in a pane does the same.

The installer asks whether you want the key, as it takes a few lines in herdr's config. For later:

```bash
coh key             # shows the lines, and changes nothing
coh key --write     # adds them, and keeps the old config
coh key --remove    # takes them out again
```

If ctrl+b, then shift+c does something else in your herdr already, nothing is changed: put the lines there yourself, with a key of
your choice.

### Without a repository

There the coordinator starts one other session, in a herdr workspace of its own such as `desk-work`, and gives it every
change to make. It keeps that one for the next tasks. The coordinator itself answers, researches and plans.

### When the coordinator should do it itself

It gives every change to a lead, and [a hook](how-it-works.md#the-coordinator-makes-no-changes) refuses to let it make
one. For the odd case where you want it to, type this in its chat:

```
/coh yourself fix the typo in the README
```

That lifts the hook for an hour. Coordinators that already run get this version, hook included, at their next start.

## Cleaning up

A finished topic goes away by itself within the hour. To do it yourself, type `/coh cleanup` in Claude:

| Where | What it does |
|---|---|
| in a topic's lead | removes that topic: its worktree, its tabs and its branch, here and on GitHub. The lead's session closes with it |
| in the coordinator | removes every finished topic, and says which ones it left and why |
| in the coordinator, `/coh cleanup fix-login` | removes only that one |
| anywhere else, such as a worker's tab | nothing: it says where to type it |

Finished means that everything is merged and no file is uncommitted. Otherwise nothing is removed, and it says what is
still open. You can drop the topic anyway: it first shows what you would lose, files that git
ignores included, and asks.

Even then, a topic stays while another agent in it works or waits for an answer, or while another pull request is based on
its branch.

## After a restart

When herdr's server restarts, as with a reboot, herdr opens the workspaces again and continues each Claude
conversation, but without the options Claude was started with. A coordinator then has no status line, ignores
`Compact at`, loses its role when its chat is next summarized, and may be missing from your phone.

With the plugin in herdr, which the installer adds, that puts itself right within half a minute after you open herdr. Each
coordinator and general session that was running comes back complete. One that you had ended with `/exit` stays ended, and one that
you're using at that moment isn't interrupted. If it still can't come back after two minutes, herdr tells you. Each coordinator does its start routine then, which costs a turn. To turn it off, for one
project or for all, tell the coordinator, or see [`Resume`](settings.md).

By hand, in a terminal in any herdr pane. After `/exit` in a coordinator, its own pane will do: it comes back there.

```bash
coh resume                    # every coordinator and general session that needs it
coh resume website            # just this project's, or the one of that name
coh resume website --fresh    # a new conversation if there is none to continue
```

Each comes back in its pane with its conversation, its name on the phone, its role and the project's settings, and a
coordinator with its dashboard too. `coh resume` says what it did with each:

- **Already complete**: left alone.
- **Continued by herdr**: that Claude is ended first, only if it's idle, and any background job it has ends with it. One
  that is working or waits for an answer is left alone, and so is one where you typed something that isn't sent yet: run it again
  later.
- **No Claude in the pane**, for example with herdr's `resume_agents_on_restore` off: the latest conversation of that
  name in that folder is continued.
- **Several panes it could be in**: type it in the one you want it in.
- **Something may be typed at the prompt of its pane**: that is never run or lost. It comes back in a new pane, and the old one stays
  open beside it. To see how an empty prompt looks in your shell, a small pane opens for a moment and closes again. If yours looks
  different each time, such as with how long the last command took, that counts as typed too.
- **herdr still has its name on another pane**: it tells you which one. Close that, and run it again.
- **No conversation found**: nothing is started without `--fresh`.

Claude Code may ask how to continue a long, old conversation. Answer it in the pane.

Leads and workers aren't covered: herdr continues them, without their status line and
[message color](settings.md#your-messages-in-color).

`coh resume` also names the tabs of open sessions `coordinator` and `general` if they still have herdr's number for a
name. It never renames one you named.

## Updating

```bash
coh --version          # co-herdr 0.1.0, or co-herdr 0.1.0 and 3 commits since (1a2b3c4 on main)
coh update             # the latest release, or the latest main for a clone that is on main
coh update --release   # from main to the releases, from then on
coh update --main      # and back
```

What is installed are links into the clone, so what the clone has checked out is what runs on that machine.
`coh update` changes nothing in a clone with uncommitted changes, or on a branch of your own.

A version comes with a small program, which reads your settings and draws the panes. `coh update` gets it first, and changes
nothing if it isn't there yet, as in the minutes after a change on `main`. The next pane you start runs the new one, and
so does [herdr's bar](dashboard.md#the-look-of-herdr-itself). A pane that is open runs the old one until you press
Ctrl-C in it and run `coh layout`.

If you used `coh sidebar --write`, `coh update` also brings those lines in herdr's config
[up to date](dashboard.md#the-look-of-herdr-itself), and keeps a backup.

The releases named `panes-…` on GitHub are only that program, not a version of co-herdr.

### From before January 2027

co-herdr's own files were in `~/.claude/co-herdr` until then. `coh update` moves them to `~/.config/heel`, once, and leaves
a link at the old place, so everything that is open goes on working. Links of yours arrive as links, and what they lead to
isn't touched; one that leads out of the folder by a relative path gets its full path. Your settings as they were are in
`~/.config/heel/backup/before-move`. Where they are links, it has only those links: the repo that they lead to is the backup
then. An old folder that is found beside the new one later doesn't count. Only links of yours are taken out of it. The rest is
kept as `~/.claude/co-herdr.before-co-herdr`, and the update names the settings in it. Stopped halfway, it goes on at the
next `coh update`. With the files in a repo of your own, see [Settings](settings.md#in-a-repo-of-your-own).

### From before the first release

- A clone from then is on `main`, and stays there until you say `coh update --release`. If its `coh` doesn't know
  `update` yet, run `git pull` in the clone first.
- The project was called herdr-coord until December 2026. Coming from then, or from a version without the dashboard, run
  `git pull` and then `./install.sh` in the clone, right after each other: until then, new leads can't find their
  instructions. That gives you `coh` and `/coh`, and moves `~/.claude/herdr-coord` to `~/.config/heel`, with your
  settings. The command `coordinator` goes on working, and the clone's folder can keep its name.
- The skills from then, such as `/coord` and `kickoff`, are gone: an update takes their links away, and leaves a skill of
  your own with such a name alone. A coordinator, lead or worker that was started before the skills were called `coh-…`,
  on December 26, 2026, still asks for the old names. End it and run `coh resume` for a coordinator, or let a lead finish
  before you update.

If herdr has co-herdr from its marketplace, `herdr plugin update` updates the plugin, and asks whether to update co-herdr too.
`coh update` alone is enough: all that the plugin does is call `coh`.

## Uninstalling

```bash
coh uninstall
```

End the coordinators first, each with `/exit`, and merge or push what their leads have. It lists what it takes away and asks: the
plugin, the key and [the look](dashboard.md#the-look-of-herdr-itself) in herdr, the command and the skills, and co-herdr itself in
`~/.local/share/co-herdr`, if all in there is surely ours.

These stay, and it says where they are:

- your settings, rules and "Next up" lists, in `~/.config/heel`, and what the scripts remembered, in `~/.local/state/heel`: delete
  the two folders if you don't want them anymore. If you set `XDG_CONFIG_HOME` or `XDG_STATE_HOME`, they're in there instead;
- your projects, with every branch and worktree;
- co-herdr's own folder, if you cloned it yourself, or if there may be something of yours in it: a file, a git hook, or a commit, a
  branch or a tag that GitHub doesn't have. It says which. Offline it stays too, as GitHub can't be asked;
- a file of yours that the installer moved out of the way, as `<name>.before-co-herdr`;
- herdr, Claude Code and the other tools. If you don't use herdr without co-herdr: `herdr integration uninstall claude`, and
  `rm -r ~/.claude/skills/herdr`. The line for your `PATH` is in your shell's file, such as `~/.zshrc`, below "Where co-herdr puts
  coh".

`herdr plugin uninstall heel` only takes away the plugin: the key does nothing then, and coordinators don't come back by themselves.
