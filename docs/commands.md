# Commands

There are two: `/heel`, which you type in Claude, and `heel`, which you type in a terminal. `heel init` works in
any terminal. Resuming, opening panes and `/heel` need one inside herdr.

`heel help` lists what you can type in a terminal:

```
heel: start and watch Heel's Claude sessions

Start
  heel init            set up this project: coordinator and general session
  heel <name>          start only a coordinator, with a name you pick
  heel open            go to this project's coordinator, or start it
  heel resume          bring them back after a restart of herdr

Watch
  heel report          your topics, and where each one stands, until Ctrl-C
  heel usage           your plan's limits, and today's tokens, until Ctrl-C
  heel layout          open these two in panes beside the coordinator

Heel itself
  heel settings        see and change what is set, for one project or for all
  heel key             a key in herdr for heel open
  heel sidebar         give herdr itself a calmer look
  heel bar             print the plan limits once: herdr's own bar runs this
  heel update          get the latest version
  heel uninstall       take Heel away, and leave your settings and work
  heel --version       say which version this is
  heel help <command>  one command and its flags: heel help init, heel help name

In Claude, type /heel to start or bring back the coordinator of a project.
```

`heel help <command>`, or `heel <command> --help`, shows one command with a line for each of its flags. For `heel <name>`
that's `heel help name`.

`heel report` and `heel usage` take over the terminal you type them in, until you press Ctrl-C. To have them in panes of their
own beside the coordinator, type `heel layout`.

The two side by side:

| | `/heel` in Claude | `heel` in a terminal |
|---|---|---|
| **Start** a project's coordinator and general session | `/heel`, in a session in the project's folder | `heel init`, in the project's folder |
| **Go to it**, or start it | | `heel open`, or [the key](#the-key) in herdr |
| Start only a coordinator, with a name you pick | | `heel <name>`, in the project's folder |
| **Bring them back** after a restart of herdr | `/heel`: this project's coordinator | `heel resume`: all of them |
| **Report and usage** | `/heel report`, `/heel usage`: as a list, and [the pane](dashboard.md) opens again if it was closed | `heel report`, `heel usage`: live in this terminal, until Ctrl-C. `--once` prints it once |
| Open the closed panes beside a coordinator | `/heel report`, `/heel usage`: that one | `heel layout`: all of them |
| **Settings** | `/heel settings`: as a list, and [the table](settings.md#the-table) opens in a pane. Or say what you want changed | `heel settings`: the table, to change them. `--once` prints them. The flags of `heel init` and `heel <name>` set them too |
| **Start a lead** for a topic | `/heel kickoff <topic>`, in the coordinator | |
| **Clean up** topics | [`/heel cleanup`](#cleaning-up), in a lead or in the coordinator | |
| Have the coordinator do something itself | [`/heel yourself <task>`](#when-the-coordinator-should-do-it-itself) | |
| **Update** Heel | | `heel update` |
| See the version, or the commands and their flags | | `heel --version`, `heel help`, `heel help <command>` |
| Give herdr [a calmer look](dashboard.md#the-look-of-herdr-itself) | | `heel sidebar`; `heel bar` is the line that herdr's own bar runs |

## Starting a coordinator

```bash
heel init                               # the project you're in
heel init ~/code/website                # one in another folder: website and website-general on your phone
heel init ~/code/website --no-general   # just the coordinator
heel web ~/code/website                 # a name you pick: web on your phone, web-coord in herdr
heel api ~/code/api --review thorough --merge coordinator
heel --no-repo desk ~/Desk              # one without a repository: research, ideas, odd jobs
```

`heel help init` and `heel help name` list the flags. They set the [settings](settings.md) of that project alone. A value that is
the same as for all your projects isn't kept there: the project then follows the shared one.

In herdr, `init` gives the coordinator and the general session a worktree each, labelled `coordinator` and `general`,
under the project. In a folder without a repository, both run in the folder itself, labelled `website-coord` and
`website-general`.

In a terminal outside herdr, `init` starts herdr if it isn't running, and opens it with the coordinator in front. What only you
can answer comes first: a login to Claude or GitHub if there is none, and whether Claude Code may work in this folder. Those are
their own questions, and without a yes to the last, nothing is started. The first time in a project you also see its
[settings](settings.md#the-table), unless you gave some in the command: Enter takes them as they are.

Type it again whenever you like: it brings back what it started, also if you stopped it halfway the first time. A coordinator
with a name you picked is another one, which `heel resume` brings back.

The coordinator starts to work by itself: it starts the hourly cleanup, picks up leads that are already there, and says hello. It
doesn't ask for settings: what you haven't set has a default.

`/heel` in Claude, in a session in herdr, runs `heel init` the first time. After that it brings the project's coordinator
back, also when its workspace was closed, or says where it already runs. Claude never runs `/heel` on its own.

### The key

In herdr, press ctrl+b, then shift+c, in any pane of a project. That goes to its coordinator. If none runs, a small window opens:
one that you had comes back, and a first one is started after you say yes. `heel open` in a pane does the same.

The installer asks whether you want the key, as it takes a few lines in herdr's config. For later:

```bash
heel key            # shows the lines, and changes nothing
heel key --write    # adds them, and keeps the old config
heel key --remove   # takes them out again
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
/heel yourself fix the typo in the README
```

That lifts the hook for an hour. Coordinators that already run get this version, hook included, at their next start.

## Cleaning up

A finished topic goes away by itself within the hour. To do it yourself, type `/heel cleanup` in Claude:

| Where | What it does |
|---|---|
| in a topic's lead | removes that topic: its worktree, its tabs and its branch, here and on GitHub. The lead's session closes with it |
| in the coordinator | removes every finished topic, and says which ones it left and why |
| in the coordinator, `/heel cleanup fix-login` | removes only that one |
| anywhere else, such as a worker's tab | nothing: it says where to type it |

Finished means that everything is merged, also what its lead has gone on with in another branch, and no file is uncommitted. One whose
lead still waits for the coordinator, or where you wrote to the lead or a worker since the coordinator did, doesn't go by itself. Otherwise nothing is removed, and it says what is
still open. You can drop the topic anyway: it first shows what you would lose, files that git
ignores included, and asks.

Even then, a topic stays while another agent in it works or waits for an answer, or while another pull request is based on
its branch.

## After a restart

When herdr's server restarts, as with a reboot, herdr opens the workspaces again and continues each Claude conversation.

**This goes by itself.** Everyone comes back as they were: coordinators with their role, their dashboard and on
your phone, leads and workers with their model and settings. A coordinator does its start routine, and a lead or a worker that was in the
middle of its work goes on. One that you had ended with `/exit` stays ended. If a coordinator can't come back, herdr tells you. With the
setting [`Resume`](settings.md#what-you-can-set) off, nobody goes on by themselves: leads and workers wait for a prompt, and the
coordinator for `heel resume`.

**For one that came back incomplete**, there is `heel resume`. Such a coordinator has no status line, ignores
`Compact at`, loses its role when its chat is next summarized, and may be missing from your phone. That can happen to one that was
started with a version before 0.4.0, or that had no turn yet. Type it in a terminal in any herdr pane. After `/exit` in a coordinator,
its own pane will do: it comes back there.

```bash
heel resume                   # every coordinator and general session that needs it
heel resume website           # just this project's, or the one of that name
heel resume website --fresh   # a new conversation if there is none to continue
```

Each comes back in its pane with its conversation, its name on the phone, its role and the project's settings, and a
coordinator with its dashboard too. `heel resume` says what it did with each:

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

`heel resume` leaves leads and workers alone.

`heel resume` also names the tabs of open sessions `coordinator` and `general` if they still have herdr's number for a
name. It never renames one you named.

## Updating

```bash
heel --version         # Heel 0.1.0, or Heel 0.1.0 and 3 commits since (1a2b3c4 on main)
heel update            # the latest release, or the latest main for a clone that is on main
heel update --release  # from main to the releases, from then on
heel update --main     # and back
```

What is installed are links into the clone, so what the clone has checked out is what runs on that machine.
`heel update` changes nothing in a clone with uncommitted changes, or on a branch of your own.

A version comes with a small program, which reads your settings and draws the panes. `heel update` gets it first, and changes
nothing if it isn't there yet, as in the minutes after a change on `main`. The next pane you start runs the new one, and
so does [herdr's bar](dashboard.md#the-look-of-herdr-itself). A pane that is open runs the old one until you press
Ctrl-C in it and run `heel layout`.

If you used `heel sidebar --write`, `heel update` also brings those lines in herdr's config
[up to date](dashboard.md#the-look-of-herdr-itself), and keeps a backup.

If you installed it with `herdr plugin install`, `herdr plugin update` updates the plugin, and asks whether to update Heel too.
`heel update` alone is enough: all that the plugin does is call `heel`.

The releases named `panes-…` on GitHub are only that program, not a version of Heel.

### From before the name Heel

Until January 2027 Heel was called co-herdr. An update brings the new names, once, and what you have goes on working:

| Until then | Now | The old one |
|---|---|---|
| `coh` in a terminal | `heel` | goes on working where it was installed, and says the new name once |
| `/coh` in Claude Code | `/heel` | goes on working there too, and says it once |
| the skills `coh-…` | `heel-…` | their scripts go on working for chats that are open. In Claude Code's list are only the new ones |
| `~/.claude/co-herdr` | `~/.config/heel` | is a link to the new folder |
| `COH_…`, the variables | `HEEL_…` | count where the new one isn't set |
| lines and a key in herdr's config | the same, with the new name | an update changes the lines, and `heel uninstall` finds both |
| a clone in `~/.local/share/co-herdr` | `~/.local/share/heel` for a new install | stays where it is |

An install from now on has only the new names. `heel uninstall` takes the old ones away too.

The settings move to `~/.config/heel`, and links of yours arrive as links: what they lead to isn't touched. One that leads
out of the folder by a relative path gets its full path. Your settings as they were are in `~/.config/heel/backup/before-move`.
Where they are links, it has only those links: the repo that they lead to is the backup then. An old folder that is found
beside the new one later doesn't count. Only links of yours are taken out of it. The rest is kept as
`~/.claude/co-herdr.before-heel`, and the update names the settings in it. Stopped halfway, it goes on at the next
`heel update`.

If a repo or a script of yours links your settings to the old folder, that goes on working on a machine that has it.
Write `~/.config/heel` there when you get to it: a new machine has no `~/.claude/co-herdr`. If the script deletes the old
folder and makes it anew, the next `heel` brings what is in it to the right place. If your repo has all of `~/.claude`,
the update moves the files out of it: commit that, add them where the repo keeps `~/.config`, and leave out
`.claude/co-herdr`, which is only a link.

### From before the first release

- A clone from then is on `main`, and stays there until you say `heel update --release`. If its command doesn't know
  `update` yet, run `git pull` in the clone first.
- The project was called herdr-coord until December 2026, with the command `coordinator`. Coming from then, or from a
  version without the dashboard, run `git pull` and then `./install.sh` in the clone, right after each other: until then,
  new leads can't find their instructions. That gives you `heel` and `/heel`, and moves `~/.claude/herdr-coord` to
  `~/.config/heel`, with your settings. The command `coordinator` goes on working, and the clone's folder can keep its name.
- The skills from then, such as `/coord` and `kickoff`, are gone: an update takes their links away, and leaves a skill of
  your own with such a name alone. A coordinator, lead or worker that was started before December 26, 2026, still asks for
  them. End it and run `heel resume` for a coordinator, or let a lead finish before you update.


## Uninstalling

```bash
heel uninstall
```

End the coordinators and the general sessions first, each with `/exit`, and merge or push what the leads have. It lists what it takes away and asks: the
plugin, the key and [the look](dashboard.md#the-look-of-herdr-itself) in herdr, the command and the skills, and Heel itself in
`~/.local/share/heel`, or where an older install put it, if all in there is surely ours.

These stay, and it says where they are:

- your settings, rules and "Next up" lists, in `~/.config/heel`, and what the scripts remembered, in `~/.local/state/heel`: delete
  the two folders if you don't want them anymore. If you set `XDG_CONFIG_HOME` or `XDG_STATE_HOME`, they're in there instead;
- your projects, with every branch and worktree;
- Heel's own folder, if you cloned it somewhere else, or if there may be something of yours in it: a file, a git hook, or a commit, a
  branch or a tag that GitHub doesn't have. It says which. Offline it stays too, as GitHub can't be asked;
- a file of yours that the installer moved out of the way, as `<name>.before-heel`;
- herdr, Claude Code and the other tools. If you don't use herdr without Heel: `herdr integration uninstall claude`, and
  `rm -r ~/.claude/skills/herdr`. The line for your `PATH` is in your shell's file, such as `~/.zshrc`, below "Where Heel puts
  heel".

`herdr plugin uninstall heel` only takes away the plugin: the key does nothing then, and a coordinator that came back incomplete
stays so until you type `heel resume`.
