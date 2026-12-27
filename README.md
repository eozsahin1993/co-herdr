# co-herdr

**Run and manage a team of AI agents in [herdr](https://herdr.dev/tui/), the terminal for coding agents.**

You tell one coordinator what you want, at your computer or from your phone. It gives each topic
to a Claude Code session of its own, in its own git worktree. Each one ends in a pull request that
has passed CI and, unless you turn that off, a review by another agent. You only hear about what is done, blocked or failed.

**You need** a Mac or Linux, the terminal version of herdr (0.9), [Claude Code](https://claude.com/claude-code), `git`, `jq`,
the GitHub CLI (`gh`), and a project on GitHub. Every agent is a Claude Code session, and counts toward your usage there.

```bash
git clone https://github.com/eozsahin1993/co-herdr ~/co-herdr
~/co-herdr/install.sh
coh init ~/code/website     # in a herdr pane, with the path of your project
```

`coh` is co-herdr's command, and a herdr pane is a terminal inside herdr. The [quick start](#quick-start) has each step.

![A recording. You ask the coordinator for two things, and it starts two leads. The report shows how far each one is, from work to merged. One lead asks a question, you answer, and both pull requests are merged after your review.](docs/demo.gif)

*The report in the recording is the real one, on made-up topics. The chat is shortened, and the waiting is
cut out.*

## How it works

- **The coordinator** is the one you talk to. It starts a lead per topic, checks what comes
  back, and merges or hands over to you. It never writes code.
- **A lead** owns one topic, from plan to a reviewed, green pull request. More on the same
  topic goes to the same lead.
- **A worker** does one part of a bigger topic for its lead, such as the tests or some research. Simple
  topics have none.

What that's like:

- **Nothing reaches you unchecked.** By default, a fresh reviewer skims every change. CI has to pass, and the
  coordinator has the diff checked too.
- **You merge,** or you let the coordinator do it: that's a [setting](docs/settings.md).
- **Questions stay with their topic.** A lead that asks you something shows as blocked in herdr,
  and you answer in its pane. Away from the computer, ask the coordinator what the question is, and it passes
  your answer on.
- **You can talk to a lead directly.** Nothing of its topic is merged or removed while you do. Say "I'll review this one",
  to it or to the coordinator, and it waits for your word.
- **It tidies up.** Finished worktrees and branches are removed.

[How it works inside](docs/how-it-works.md) has a diagram, the skills and the files.

## Quick start

### 1. What you need

| You need | Why | Get it |
|---|---|---|
| [herdr](https://herdr.dev/tui/), the terminal version | the workspaces, worktrees and agents | `brew install herdr` |
| [Claude Code](https://claude.com/claude-code), logged in | every agent is a Claude Code session, and its app shows the coordinator on your phone | see its docs |
| GitHub CLI, logged in | pull requests, CI and merges | `brew install gh`, then `gh auth login` |
| `git`, `jq` and `curl` | worktrees, reading herdr's answers, downloads | `brew install git jq`; a Mac has `curl` |
| `gh stack`, optional | GitHub's stacked pull requests, for `--prs stacked` | `gh extension install github/gh-stack` |

co-herdr is tested with herdr 0.9.5. The newer Herdr desktop app is a different program with a server of its own,
and co-herdr isn't made for it.
No agent other than Claude Code has been tried: [`agents/`](agents/README.md) says what another one needs.

### 2. Install

In a terminal:

```bash
git clone https://github.com/eozsahin1993/co-herdr ~/co-herdr
~/co-herdr/install.sh --dry-run    # optional: shows what it would do
~/co-herdr/install.sh
```

This moves the clone to the latest release, and links the `coh` command into `~/.local/bin` and the rest into
`~/.claude`. `~/.local/bin` has to be on your `PATH`: the installer says so if it isn't, or if a tool is missing. It
also adds herdr's own skill, which teaches agents the herdr commands. A file
that is in the way is kept, as `<name>.before-co-herdr`.

### 3. Start a coordinator

Run `herdr` in a terminal. If Claude Code is new in your project, start `claude` there once, and answer what it
asks about logging in and trusting the folder. Then, in any herdr pane:

```bash
coh init ~/code/website
```

This opens the project in herdr with two sessions, which are also in the Claude app on your phone:

- **`website`**, the coordinator, for tasks, leads and pull requests. It has two panes beside it: the
  [report and the usage](docs/dashboard.md).
- **`website-general`**, for questions and research. It doesn't change the project, and passes on what is to be
  built. `coh init ~/code/website --no-general` leaves it out.

The coordinator first asks you for the [settings](docs/settings.md) it needs, such as who merges. Then tell it what you want,
in your own words.

You can also start it from Claude: run `claude` in the project, in herdr, and type `/coh`. The next time,
that brings the coordinator back. The session you type it in stays an ordinary one, so you can close it.

## The commands you'll use

Only a slash means Claude. Everything else you type in a terminal.

| Where | What | For |
|---|---|---|
| **In a terminal** | `coh init` | set up a project |
| | `coh report`, `coh usage` | see how far everything is, and what it has used |
| | `coh resume` | bring coordinators back after herdr restarts, as after a reboot |
| | `coh update` | get the latest release |
| **In Claude** | `/coh` | start the project's coordinator, or bring it back |
| | `/coh report`, `/coh usage` | the same as a list in the chat, for your phone |
| | `/coh settings` | see and change the project's settings |
| | `/coh kickoff <topic>` | start a lead, in the coordinator's session. Just asking does the same |

## More

- [Commands](docs/commands.md): all of them, restarts and updates.
- [Settings](docs/settings.md): reviews, merging, permissions, models, and using fewer tokens.
- [The dashboard](docs/dashboard.md): the report, the usage, and a calmer look for herdr itself.
- [How it works inside](docs/how-it-works.md): roles, skills and files.
- [Other agents](agents/README.md): what it takes to run on something other than Claude Code.
- [Releases](https://github.com/eozsahin1993/co-herdr/releases): what's new. The ones named `panes-…` are only the
  program of the report and usage panes, and never count as the latest version.
- [Working on co-herdr](docs/developing.md): the checks, and making a release.

[MIT license](LICENSE)
