# Commands

`coh` runs in a terminal. Starting, resuming and opening panes needs a terminal inside herdr. What starts with a slash,
such as `/coh`, you type in Claude: see [the README](../README.md#the-commands).

| Command | What it does |
|---|---|
| `coh init [dir]` | sets a project up: opens it in herdr, with a coordinator and a general session |
| `coh <name> [dir]` | starts only a coordinator, with a name you pick |
| `coh report`, `coh usage` | shows [that pane](dashboard.md) live, right there, until Ctrl-C. `--once` prints it once |
| `coh layout` | opens the closed panes beside a coordinator again |
| `coh resume` | brings coordinators back after a restart of herdr |
| `coh sidebar` | shows what herdr's config needs for [a calmer look](dashboard.md#the-look-of-herdr-itself) |
| `coh bar` | one line with the plan limits. herdr's own bar runs it |
| `coh update` | gets the latest release |
| `coh --version` | says which version you have |
| `coh help` | prints every command and flag |

## Starting a coordinator

```bash
coh init ~/code/website                 # website and website-general on your phone
coh init ~/code/website --no-general    # just the coordinator
coh web ~/code/website                  # a name you pick: web on your phone, web-coord in herdr
coh api ~/code/api --review thorough --merge me
coh --no-repo desk ~/Desk               # one without a repository: research, ideas, odd jobs
```

The flags set the [settings](settings.md) of that project alone, so that the coordinator doesn't ask. A value that is
the same as for all your projects isn't kept there: the project then follows the shared one.

In herdr, `init` gives the coordinator and the general session a worktree each, labelled `coordinator` and `general`,
under the project. In a folder without a repository, both run in the folder itself, labelled `website-coord` and
`website-general`.

The coordinator starts to work by itself: it asks for settings it's missing, starts the hourly cleanup, and picks up
leads that are already there.

`/coh` in Claude, in a session in herdr, runs `coh init` the first time. After that it brings the project's coordinator
back, also when its workspace was closed, or says where it already runs. Claude never runs `/coh` on its own.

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

## After a restart

When herdr's server restarts, as with a reboot, herdr opens the workspaces again and continues each Claude
conversation, but without the options Claude was started with. A coordinator then has no status line, ignores
`Compact at`, loses its role when its chat is next summarized, and may be missing from your phone. In a terminal in any
herdr pane:

```bash
coh resume                    # every coordinator and general session that needs it
coh resume website            # just this project's, or the one of that name
coh resume website --fresh    # a new conversation if there is none to continue
```

Each comes back in its pane with its conversation, its name on the phone, its role and the project's settings, and a
coordinator with its dashboard too. `coh resume` says what it did with each:

- **Already complete**: left alone.
- **Continued by herdr**: that Claude is ended first, only if it's idle, and any background job it has ends with it. One
  that is working or waits for an answer is left alone: run it again later.
- **No Claude in the pane**, for example with herdr's `resume_agents_on_restore` off: the latest conversation of that
  name in that folder is continued.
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

If an update changed the program of the report and usage panes, the next pane you start gets the new one by itself, and
so does [herdr's bar](dashboard.md#the-look-of-herdr-itself). A pane that is open runs the old one until you press
Ctrl-C in it and run `coh layout`.

The releases named `panes-…` on GitHub are only that program, not a version of co-herdr.

### From before the first release

- A clone from then is on `main`, and stays there until you say `coh update --release`. If its `coh` doesn't know
  `update` yet, run `git pull` in the clone first.
- The project was called herdr-coord until December 2026. Coming from then, or from a version without the dashboard, run
  `git pull` and then `./install.sh` in the clone, right after each other: until then, new leads can't find their
  instructions. That gives you `coh` and `/coh`, and moves `~/.claude/herdr-coord` to `~/.claude/co-herdr`, with your
  settings. The old names go on working for now, also in open sessions, and the clone's folder can keep its name.

## Uninstalling

End the coordinators and leads first, and merge or push what you want to keep. If you used `coh sidebar --write`, take its
lines out of `~/.config/herdr/config.toml`, from `# co-herdr: names only` to `panel_bg = "reset"`, and run
`herdr server reload-config`: herdr's bar would go on calling `coh`. Then:

```bash
rm ~/.local/bin/coh ~/.claude/skills/coh{,-cleanup,-kickoff,-review,-settings,-watch}
rm -f ~/.claude/themes/co-herdr-{theme,{blue,teal,purple,amber}{,-light}}.json
rm -rf ~/.claude/co-herdr ~/co-herdr
```

This also deletes your settings and rules, and every project's "Next up" list, and any work of your own in the clone that isn't
pushed. If you don't use herdr without co-herdr: `herdr integration uninstall claude`, and `rm -r ~/.claude/skills/herdr`.
A file of yours that the installer moved out of the way is still there, as `<name>.before-co-herdr`.
