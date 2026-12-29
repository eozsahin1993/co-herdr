# Heel

herdr manages your agents. Heel manages your tasks.

**A structured team of AI agents, in your terminal.** You talk to one coordinator, at your computer or from your phone. Every
task gets a lead, and workers when it's worth splitting. You see all of it live, and hear when someone needs you.

[herdr](https://herdr.dev/tui/) takes care of panes, tabs, and who is busy. Heel takes care of how a task is split, who does
it, and how it's reviewed and merged. It's opinionated: those decisions are made, so you just say what you want, and you can
[change them](docs/settings.md). It works with Claude Code, and no other agent yet.

![The herdr window. At the left, the sessions, and below them who needs you and why. In the middle, the chat with the coordinator. At the right, the report with how far each task is, from work to merged, and below it the tokens of each task. The plan's limits are at the top.](docs/pictures/layout.png)

## The team

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/how-dark.svg">
  <img src="docs/pictures/how-light.svg" width="616" alt="You tell the coordinator what you want. It starts one lead per task, each on its own branch. Three leads work side by side, and one of them has three workers, which share its branch. Each lead makes one pull request, which is reviewed and passes CI. You merge it, or the coordinator does.">
</picture>
</p>

| Agent | What it does |
|---|---|
| **Coordinator** | Plans, hands out tasks, checks the results and reports to you. herdr tells it when a lead is done or needs you, so it spends no tokens on waiting. It changes no files itself: [a guard](docs/how-it-works.md#the-coordinator-makes-no-changes) reminds it of that until you lift it. |
| **Lead** | Owns one task, also called a topic. It changes the code on its own branch, has it reviewed by a fresh agent, and opens the pull request. It does a simple task alone, and splits one with independent parts among workers. |
| **Worker** | Does one of those parts, side by side with the others. They share the lead's branch and pull request. |

**You set how much runs by itself.** By default a fresh agent reviews every change, and you say what is merged. The review
can also be thorough, or off, and the coordinator can merge what passed. Each role can have [its own model and
effort](docs/settings.md#models-and-effort), such as a cheaper model for workers. Otherwise it's your Claude Code default.

## What you see and hear

<img src="docs/demo.gif" width="680" alt="A recording. You ask for two things, and two sessions start. The report shows how far each one is. One asks a question, you answer it, and both pull requests are merged after you say so.">

*The real report, on a made-up project. The chat is shortened and the waiting is cut out.*

The report, the usage and the sidebar share the colors of your herdr theme.

- **Report:** every task, how far it is, and what it asks you.
- **Usage:** each task's tokens today, and your plan's limits.
- **Sidebar:** every agent and its status. After [one command](docs/dashboard.md#the-look-of-herdr-itself) it's as in the
  picture at the top: who needs you first, in which project, and why.
- **Sound:** when an agent you aren't looking at needs you or is done. Pop-ups too, if you turn them on in herdr.
- **Phone:** the coordinator is in the Claude app from the start. On the go you talk to that one chat, instead of switching
  between sessions: it knows every task, tells you who needs you, and passes your answers on. It can also [notify
  you](#use-it-from-your-phone), once you turn that on.

## Install

You need a Mac or Linux, a project on GitHub, and [Claude Code](https://claude.com/claude-code), logged in with a Claude
plan. Every session counts toward that plan's usage.

**What may they do without asking?** All of them run in Claude Code's auto mode: ordinary steps, such as edits, tests,
commits and pull requests, run by themselves, and risky ones are checked or blocked. You can have every step ask you
instead: [permissions](docs/settings.md#permissions).

**1. Get the tools.** With [Homebrew](https://brew.sh):

```bash
brew install herdr gh git jq
gh auth login
```

On Linux without Homebrew, get herdr with `curl -fsSL https://herdr.dev/install.sh | sh`, and the others from your package
manager. Then run `gh auth login`.

This herdr is the terminal version, and Heel is tested with its version 0.9.5. The Herdr desktop app is a different
program, and Heel isn't made for it.

**2. Put `~/.local/bin` on your `PATH`,** where `heel` goes, and herdr's own Linux installer puts herdr. Skip this if
`echo $PATH` shows it already. Else run this, and open a new terminal window:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
```

With bash, use `~/.bashrc` on Linux and `~/.bash_profile` on a Mac.

**3. Get Heel.**

```bash
git clone https://github.com/eozsahin1993/herdr-heel ~/herdr-heel
~/herdr-heel/install.sh
herdr integration install claude
heel --version
```

The third line adds a small hook to Claude Code. With it, the report can show what a lead asks you. The last one only
checks that `heel` is there.

## Your first task

The project here is `~/code/website`. Use the path of yours.

**1. Open herdr.** In a terminal, type:

```bash
herdr
```

The first time, press Enter at the welcome, then Esc. You now have a terminal inside herdr, called a pane.

**2. Let Claude Code know your project.** Skip this if you have used it there before. In that pane:

```bash
cd ~/code/website
claude
```

Say yes when it asks whether you trust the folder, then type `/exit`.

**3. Start the coordinator.** In the same pane:

```bash
heel init ~/code/website
```

This takes about a minute, and prints where the coordinator is. It's then in the list at the left, as `coordinator`.
Click it. Later, with some tasks open, it looks like this:

![The herdr window, with four numbered parts: the list of sessions at the left, the chat with the coordinator in the middle, and the report above the usage at the right.](docs/pictures/window.png)

1. **Your sessions.** Click one to go there. Colors mean the same everywhere, in your herdr theme's own shades:
   - **yellow**: agents are busy
   - **red**: stuck, needs an answer
   - **teal**: finished, take a look
   - **green**: idle

   `general` is a second Claude, for questions that aren't tasks.
2. **The coordinator.** You type here.
3. **The report:** every task, and how far it is.
4. **The usage:** how much of your Claude plan is used.

**4. Answer its questions.** The first time, the coordinator asks four things: how much review you want, who merges, one
or several pull requests per task, and how many sessions may work at once. The defaults are fine: every change is
reviewed, and nothing is merged until you say so.

**5. Say what you want,** in your own words:

> People get logged out too often. And orders need a CSV export.

It starts two leads, `fix-login-timeout` and `feat-export-csv`. They appear in the list and in the report. You can leave
them to it.

**6. Answer a lead that needs you.** The coordinator tells you, and the report shows it in red as **needs you**:

> fix-login-timeout is blocked: it waits for your answer.

Click its row in the report. You are now in that lead's pane, with its question. Pick an answer with the arrow keys and
press Enter, or type your own. Then click `coordinator` at the left to go back. Or just tell the coordinator your
answer, as in the recording: it passes it on.

**7. Merge.** The coordinator tells you when a pull request is ready:

> fix-login-timeout is ready for you: #42. Reviewed, CI passed, and I had the diff checked.

Click `#42` in the report to look at it on GitHub. If you like it, tell the coordinator:

> Merge #42.

It merges, and cleans up the lead and its branch. That's all of it.

## Everyday use

### Ask for something

Tell the coordinator, as many things at once as you like. Each one becomes a task with its own lead. For more on a task
that's still open, say that too: "the export also needs the order date". It goes to the same lead. To drop a task, say
so.

For a question or some research, use `general`.

### Read the report

<img src="docs/pictures/report.png" width="600" alt="The report. A red topic needs you, and shows its question. A teal one waits for your review and has the number of its pull request. A yellow one is working. The merged pull requests are below.">

The dots are the steps of a task, from left to right: **work → pull request → CI → review → merged**. A project without CI
has no dot for it. The one for the review is full once another Claude has looked at the last change, or the pull request is
approved on GitHub.

| Label | What it means | What you do |
|---|---|---|
| **needs you** | the lead asks something, shown below it | click the row, and answer |
| **your review** | the pull request is ready and checked | look at it, then say "merge it" |
| **working**, **running tests** | the lead is busy | nothing |
| **reviewing** | another Claude looks at the change | nothing |
| **to check** | the lead is finished, and the coordinator checks its last change next | nothing. If it stays, ask the coordinator |
| **to merge** | that check passed, and the coordinator merges it next | the same |
| **on hold** | you're talking with its lead, or wanted it kept | say when it can go on |
| **waiting** | it needs another task's work, named below it, and goes on once that is merged | nothing |
| **queued** | you set how many may be [busy at once](docs/settings.md), and there's no place yet. The coordinator starts it once there is one | nothing |
| **CI running**, **fixing CI** | the lead waits for CI, or works on what it found | nothing |
| **CI failed** | and nobody works on it yet. The coordinator sends the lead back to it | nothing |
| **CI not run** | CI was cancelled before it began, so it neither passed nor failed | ask the coordinator to start it again |
| **done** or **idle** | the lead stopped before it had a pull request. The coordinator looks at what it did, and tells you if it needs you | nothing |

- Click a task to go to its lead. Click an underlined `#41` to open that pull request.
- `+2` on a row means that the lead started two helpers for parts of its task, called workers.
- A `?` in place of the dot for CI means that your GitHub login can't read the CI results, and a `⊘` that CI was cancelled
  before it began.

[More about the report and the usage](docs/dashboard.md)

### Review, and merge

- **Merge:** tell the coordinator "merge #42", or merge it on GitHub. Either way, the lead is cleaned up afterwards, within the hour. To
  do it at once, type `/heel cleanup` in the lead.
- **Ask for a change:** tell the coordinator what should be different. The lead changes it, and it comes back to you.
- **Stop being asked:** say "from now on, merge by yourself". It then merges what passed the review and CI.

### Talk to a lead yourself

Click it and type. Nothing of its task is merged or removed while you two are talking. When you're done, tell the lead
so.

### Use it from your phone

Open the Claude app, with the same account as on your computer, and go to the **Code** tab. The coordinator is there
under your project's name, here `website` (in herdr it's `website-coord`), and `general` is `website-general`. Your
computer has to stay on and awake.

- **Leads aren't there.** Ask the coordinator "what does it ask?", then tell it your answer. It passes it on.
- **"What did I miss?"** gives you the report as a list.
- **For notifications,** type `/config` in any Claude Code session on your computer, and turn on **Push when Claude
  decides**.

It isn't there? On a Team or Enterprise plan, an owner first has to turn on [Remote
Control](https://code.claude.com/docs/en/remote-control). It doesn't work with an API key.

### Stop, and come back

- **Close herdr:** press `ctrl+b`, then `q`. Everything goes on running. `herdr` brings you back.
- **After a reboot:** open `herdr`, click your project at the left, here `website`, and type `heel resume` there.
- **The report or the usage is gone:** ask the coordinator to open it again.

### Change a setting

Tell the coordinator: "review more thoroughly", "at most two leads at once". That counts for all your projects, unless
you add "in this project". Only who merges is always for one project. Or type `/heel settings` in its chat: a table
opens to flip them in. [What you can set](docs/settings.md)

### Update

```bash
heel update
```

## The commands

You mostly just talk to the coordinator. There is one name to remember: `/heel` in Claude, and `heel` in a terminal in herdr.

| | In Claude | In a terminal |
|---|---|---|
| start a project's coordinator, or bring it back | `/heel` | `heel init ~/code/website`, `heel resume` |
| see the report, or the usage | `/heel report`, `/heel usage`: a list, also for your phone | `heel report`, `heel usage`: live in that terminal, until Ctrl-C |
| open the report and the usage beside the coordinator again | `/heel report`, `/heel usage` | `heel layout` |
| see the settings, and change them | `/heel settings`, then say what you want changed | `heel settings`: a table to flip them in |
| start a lead for a task | `/heel kickoff <topic>` | |
| clean up finished tasks | `/heel cleanup` | |
| have the coordinator do something itself, without a lead | `/heel yourself <task>` | |
| get the latest release | | `heel update` |
| see the commands, or one with its flags | | `heel help`, `heel help init` |

[All commands](docs/commands.md)

## More

- [Commands](docs/commands.md): every command and flag, restarts, projects without a repository.
- [Settings](docs/settings.md): reviews, merging, permissions, models, and using fewer tokens.
- [The dashboard](docs/dashboard.md): the report, the usage, and a calmer look for herdr itself.
- [How it works inside](docs/how-it-works.md): workers, skills, files, and what the installer puts where.
- [Working on Heel](docs/developing.md), and [running it on another agent](agents/README.md) than Claude Code.
- [Releases](https://github.com/eozsahin1993/herdr-heel/releases): what's new. [Uninstall](docs/commands.md#uninstalling).

[MIT license](LICENSE)
