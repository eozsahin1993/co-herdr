# co-herdr

**Run and manage a team of AI agents in [herdr](https://herdr.dev)**

You talk to one coordinator per project. It gives each topic a lead in its own git
worktree, checks what they finish, and brings you only what needs you. All of them run
in herdr, a terminal for coding agents, where you can watch and join any of them. What
you type is `coh`.

```mermaid
flowchart TB
    you(["<b>You</b>"])
    you <-- "tasks ↓<br/>↑ done, blocked, failed" --> coord["<b>Coordinator</b><br/>one per project"]
    you <-- "questions, research" --> general["<b>General session</b><br/>changes no code"]
    general -. "things to build" .-> coord

    coord --> t1 & t2 & t3

    subgraph t1["worktree fix/login-timeout"]
        l1["<b>Lead</b><br/>tab: lead<br/><i>does it alone</i>"]
    end
    subgraph t2["worktree feat/export-csv"]
        l2["<b>Lead</b><br/>tab: lead"] --> w1["<b>Worker</b><br/>tab: exporter<br/><i>builds a part</i>"] & w2["<b>Worker</b><br/>tab: tests"] & w4["<b>Worker</b><br/>tab: research"]
    end
    subgraph t3["worktree feat/dark-mode"]
        l3["<b>Lead</b><br/>tab: lead"] --> w3["<b>Worker</b><br/>tab: review"]
    end

    t1 --> p1(["Pull request #41"])
    t2 --> p2(["Pull request #42"])
    t3 --> p3(["Pull request #43"])
    p1 & p2 & p3 --> merge["<b>Merged</b><br/>checked by the coordinator,<br/>merged by you or by it"]
```

Three roles, one meaning each:
- **The coordinator** is the one you talk to. It starts a lead per topic, checks what
  comes back, and merges or hands over. It talks only to leads, so its chat stays short.
- **A lead** owns one topic, in a worktree of its own, from plan to reviewed, green pull
  request. It's the agent in the worktree's first tab. A simple topic it does alone.
- **A worker** does one part of a bigger topic, in a tab named after it: it implements a
  module, writes tests, does research or a review, or whatever else the topic needs.
  Parts that share no files run side by side, each with its own worker. The lead briefs
  them, checks their work and closes their tabs. What would touch the same files, it
  does itself.

Terminals, logs and dev servers get tabs too.

## What it feels like

- **You say what you want,** in your own words, from anywhere. Typos and
  dictation are fine.
- **Your phone is enough.** The coordinator is in the Claude app too, so you can hand out
  work, answer and merge away from the computer.
- **The coordinator never writes code.** It starts a lead per topic, each in
  its own worktree and branch, so they never trip over each other. More on the
  same topic goes to the same lead.
- **Nothing reaches you unchecked.** Every branch gets a fresh reviewer's skim,
  green CI, and the coordinator's own look at the diff first.
- **You hear about three things only:** done (with the pull request), blocked
  (which lead waits on you) and failed.
- **Questions stay with their topic.** A lead that asks you something shows as
  blocked in herdr, and you answer in its pane. Away from the computer, ask the
  coordinator what it is, and have it pass your answer on.
- **You can talk to a lead directly.** Nothing is merged or removed while you do.
  Tell it, or the coordinator, "I'll review this one", and it waits for your word.
- **Workers don't notify you.** They run with Claude Code's notifications off.
  herdr still shows a status dot for each, so their tabs have clear names.
- **It tidies up after itself.** Finished worktrees and branches go away on
  their own.

## Before you start

co-herdr works with Claude Code today: the coordinator, the leads and the workers are all
Claude Code sessions. No other agent has been tried yet. What the scripts know about Claude
Code is kept apart in [`agents/`](agents/README.md), which says what another agent needs.

| You need | Why | Get it |
|---|---|---|
| [herdr](https://herdr.dev) | the workspaces, worktrees and agents | `brew install herdr` |
| herdr's skill | teaches agents the herdr CLI | `./install.sh` adds it, from `herdr --skill` |
| [Claude Code](https://claude.com/claude-code) | the coordinator, leads and workers, and Remote Control for your phone | see its docs |
| GitHub CLI, logged in | pull requests, CI runs, merges | `brew install gh`, then `gh auth login` |
| `gh stack`, optional | GitHub's own stacked pull requests, for `--prs stacked` | `gh extension install github/gh-stack` |
| `curl` | gets the program of the report and usage panes, for your Mac or Linux machine | it's there on a Mac |
| `git` and `jq` | worktrees, and reading herdr's JSON | `brew install git jq` |

Start coordinators from inside a herdr pane, so they can reach herdr.

## Quick start

What you type where. Only a slash means a skill; everything else is a command:

| Where | What | For |
|---|---|---|
| **In a terminal** | `./install.sh` | links it all into place |
| | `coh init`, `coh <name>` | start a project's coordinator |
| | `coh report`, `coh usage` | that screen of the dashboard, live, right there |
| | `coh layout` | open closed dashboard panes again |
| | `coh resume` | bring coordinators back after a restart of herdr |
| | `coh sidebar` | the look of herdr's own sidebar and bar |
| | `coh update`, `coh --version` | get the latest release, and see which one you have |
| **In Claude** | `/coh` | start the project's coordinator, or bring it back |
| | `/coh report`, `/coh usage` | open that dashboard pane, and get its content in the chat |
| | `/coh settings` | see and change the project's settings |
| | `/coh kickoff <topic>` | in the coordinator's session: start a lead for it, as when you just ask |
| **Nowhere:** agents use these skills by themselves | coh-kickoff, coh-watch, coh-review, coh-cleanup, coh-settings | start leads and workers, wait for them, review, tidy up, keep your settings |

To install, in a terminal:

```bash
git clone https://github.com/eozsahin1993/co-herdr ~/co-herdr
~/co-herdr/install.sh                # moves to the latest release, and links the command, the role and the skills
```

To work on co-herdr itself, run `~/co-herdr/install.sh --main` instead: that stays on `main`.

Then, in a terminal in any herdr pane:

```bash
coh init ~/code/website     # a new project: opens it in herdr, with a coordinator and a general session
coh init ~/code/website --no-general   # just the coordinator
coh web ~/code/website      # a coordinator with a name you pick: web-coord in herdr, web on your phone
coh api ~/code/api --review thorough --merge me
coh work ~/code/app --review none --merge you --prs stacked
coh --no-repo desk ~/Desk   # one for everything else: research, ideas, odd jobs
coh help                    # every command and flag
coh report                  # the live report of the project you're in, in this pane; usage likewise
coh layout                  # in a coordinator's workspace: opens closed dashboard panes again
coh resume                  # after a restart of herdr: brings every coordinator back
coh sidebar                 # a calmer look for herdr's own sidebar and bar: shows the config it needs
```

Or in Claude: open the project in herdr, start `claude` there, and type
`/coh`. The first time it runs `coh init`. After that it brings the
project's coordinator back, also when its workspace was closed, or says where it already
runs. That session doesn't become the coordinator, so you can close it. Claude never
runs this on its own.

`init` gives a project two phone sessions, like a chat app's default
channels:
- **`website`**, the coordinator: tasks, leads, pull requests.
- **`website-general`**: questions and research, about the project or not.
  It doesn't change the repo, and passes anything to build to the
  coordinator.

In herdr, each has its own worktree under the project, labelled `coordinator`
and `general`. In a folder with no repository, both run in the folder itself,
labelled `website-coord` and `website-general`. Their tabs are named `coordinator` and
`general`. In sessions already open, `coh resume`, in a terminal, names the tabs that still have
herdr's number for a name, and never one you named.

The coordinator gets to work without waiting for you: it asks for any settings
it's missing, starts the hourly cleanup, and picks up any leads already there.

Open the Claude app on your phone. The coordinator is in your Remote Control
sessions under the name you gave it. Tell it what you want.

In a terminal, `./install.sh --dry-run` in the clone shows what it would link. It keeps anything already in
the way as `<name>.before-co-herdr`. Because everything is a link, what the clone has
checked out is what runs on that machine.

### Updating

In a terminal:

```bash
coh --version          # co-herdr 0.1.0, or how far past it: co-herdr 0.1.0 and 3 commits since (1a2b3c4 on main)
coh update             # the latest release, or the latest main for a clone that is on main
coh update --release   # from main to the releases, from then on
coh update --main      # and back
```

What's new in each is in the [releases](https://github.com/eozsahin1993/co-herdr/releases). The
ones named `panes-…` there are only the panes' program, and never count as the latest version.
A clone from before the releases is on `main` and stays there until you say `coh update --release`. If its
`coh` doesn't know `update` yet, `git pull` in the clone first.
`coh update` changes nothing in a clone with uncommitted changes, or on a branch of your own.

If an update changed the program of the report and usage panes,
the next pane you start, or herdr's bar, gets the new one by itself. A pane that is open runs the old one until you press
Ctrl-C in it and run `coh layout`. Coming from a version without the dashboard, or
from herdr-coord, this project's name until December 2026, run `git pull` and then `./install.sh` in the clone, in a
terminal, right after each other: until then, new leads can't find their instructions. That gives you `coh` and `/coh`, and moves `~/.claude/herdr-coord` to `~/.claude/co-herdr`,
your settings included. The old names go on working for now, also in sessions already open. The
clone's folder can keep its old name.

## The dashboard

Every new coordinator opens with two panes beside it:

```
┌───────────────────────────┬──────────────────┐
│                           │ report           │
│                           │                  │
│                           │                  │
│ Claude, the coordinator   │                  │
│                           │                  │
│                           ├──────────────────┤
│                           │ usage            │
└───────────────────────────┴──────────────────┘
```

- **report**: one row per topic, with its status, how far it is (work, pull request,
  CI, review, merged), the time in that status, its pull request and `+2` for two
  workers. Under it is what it's doing, if there's room: the title Claude gave the session,
  or what it asks you. A worker that waits for an answer shows on its lead's row.
  Topics that wait on you come first: blocked ones in red, then a yellow
  `your review` for a pull request that waits on your own review. That's every
  one with `Merge: you`, or just the branches with
  `git config branch.<branch>.coordReview you`. The last ten merged pull requests are
  below, as far as there's room.
  The time counts from when the report first saw the status.
- **usage**: how much of your plan's 5-hour and weekly limits is used, and the
  tokens each topic used today, its workers' included. The limits aren't here if they are
  in herdr's own bar: see "The look of herdr itself".

Topics that don't fit in a pane are counted in a last line.

For a shell in the coordinator's folder, split a pane with herdr's own keys.

```
website 3 open   1 needs you

                                    work    PR      CI      review  merged
▌ ! fix-login-timeout  needs you    ◉───────○───────○───────○───────○  4m
▌   asks: Keep people signed in for 30 days?
▌ ✓ fix-token-refresh  your review  ●━━━━━━━●━━━━━━━●━━━━━━━◉───────○  1h 35m  #42
▌   Refresh the token before it runs out
▌ ▸ feat-export-csv    working      ◉━━━━━━━○───────○───────○───────○  12m  +2
▌   CSV export of the orders
```

```
Claude limits updated 2m ago

 5 hours ███████████▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒  37%  resets in 2h 29m

 week    ███████████████████▒▒▒▒▒▒▒▒▒▒▒  64%  resets in 2d 7h

tokens today

● export-csv          ██████████████████████████████   5.7M
  login-timeout       ████████████                     2.3M
```

The colors are those of your herdr theme, read from its config, and follow it when you
change it. With herdr's theme `terminal`, and for a theme that switches between light and
dark by itself, the panes can't tell: they use colors of their own, or the dark theme's.

It's all plain scripts, so it costs no tokens: the report asks herdr every 5
seconds and GitHub every 2 minutes, and the tokens are counted from Claude Code's logs on
this computer. Only the counts are taken from those.

The report is up to date at all times, also while its tab is hidden. The usage pane reads the
limits and the tokens once a minute while its tab is shown, and again within seconds when you
open it. herdr has one focus for all the screens attached to it, so a tab that only a second
screen shows counts as hidden: there the usage is read every 10 minutes.

The panes are animated: a working topic has a spinner, and light runs along the stage it's on.
What waits on you blinks. In the usage, the bars grow to their length and light runs along
them. Only the drawing moves, eight times a second: topics, limits and tokens are read no more often
for it, and it stops while the tab is hidden. If you'd rather have them stand still, tell the coordinator, or
set `Animations: off` (see "Your settings, per project"): open panes follow within seconds.

Claude Code gives the plan limits only to a status line, and only on a Claude
subscription. So coordinators, leads and workers start with a small one, passed
with `claude --settings`, that saves the numbers. Your settings files aren't
changed, and if you have a status line of your own, it still shows.

If you closed a pane, herdr's server restarted, or your coordinator is older than
the dashboard, run this in a terminal in the coordinator's workspace:

```bash
coh layout           # the report and the usage, if missing
coh layout report    # only that one: report or usage
```

It opens the panes that are missing, and starts the report and the usage again
where they fell back to a shell. It goes by the panes' names, so keep those. Panes
of your own, and any pane that runs something else, stay as they are. If you moved
things so that a missing pane has no clear place, it says so and opens none. The
coordinator runs it too, at each start and compaction.

### The report anywhere

The report and the usage are commands of their own, and the dashboard's panes run the same
ones. In a terminal, in any folder of the project, or anywhere without a repository in its
coordinator's workspace, they show it live until Ctrl-C:

```bash
coh report
coh usage --once     # print it once
```

On the phone you can't see panes. So in Claude, in the coordinator's session, type
`/coh report`, or just ask "what did I miss?". The report pane opens again if it was closed,
without taking the focus, and you get the same as a short list in the chat:

```
**website** · 3 open · 1 needs you

- **fix-login-timeout**: needs you for 4m · no pull request yet
- **fix-token-refresh**: your review for 1h 35m · #42 CI passed
- **feat-export-csv**: working for 12m · no pull request yet · +2 workers

**Merged**
- #41 fix: keep the session after a restart

**For you, after a merge**
- in a terminal, git pull in ~/code/website and run make setup (#41)

**Next up**
- Dark mode: wait for the new icons?
```

The last two come from "Next up" in the settings file, where the coordinator keeps them.
`/coh usage` does the same for the limits and tokens. In another Claude session, such as a lead's, no pane opens and you get just the
list. Without a repository, the report lists the agents beside the coordinator, so ask for
it in the coordinator's session.

### After a restart

When herdr's server restarts, as with a reboot, herdr opens the workspaces again and
continues each Claude conversation, but without the options Claude was started with. A
coordinator then has no status line, ignores `Compact at`, loses its role at the next
compaction, and may be missing from your phone. Run this in a terminal in any herdr pane:

```bash
coh resume                  # every coordinator and general session that needs it
coh resume website          # just this project's, or the one of that name
```

Each comes back in its pane with its conversation, its name on the phone, its role and
the project's settings, and a coordinator with its dashboard too. It says what it did
with each:
- **Already complete**: left alone.
- **Continued by herdr**: that Claude is ended first, only if it's idle, and any
  background job it has ends with it. One that is working, or waits for an answer, is
  left alone: run it again later.
- **No Claude in the pane**, for example with herdr's `resume_agents_on_restore` off: the
  latest conversation of that name in that folder is continued.
- **No conversation found**: nothing is started, unless you ask for a new one with
  `coh resume <name> --fresh`, in a terminal.

Claude Code may ask how to continue a long, old conversation. Answer it in the pane.
Leads and workers aren't covered: herdr continues them, without their status line.

### The order in herdr's sidebar

Each project's group reads general, coordinator, then the topics. `coh <name>`,
`coh init`, `coh resume` and each new topic put it back in that order,
and other projects keep their place. herdr can't move worktrees by hand, so this goes
through its socket, tested with herdr 0.9.5; if that can't be done, nothing else is
affected.

### The look of herdr itself

Optional: a calmer sidebar and bar in herdr, to go with the dashboard. It's only herdr's
own settings, so its keys, tabs and windows work as always:
- **Machines**: only names, in a narrow sidebar.
- **Agents**: what waits on you, and on a second line for what. A worker that waits shows as its
  lead. Below that, the leads that work, with for how long, by the minute. Everything else is
  only under Machines. Only an agent on another machine has the machine's name.
- **The bar**: both plan limits at the right of the tabs, with the time that's left. The dot
  turns yellow at 60% and red at 85%.
- **The panes** have their names in their frames.

```
 agents             active         🟢 5h ▰▰▰▰▱▱▱▱▱▱ 37% · 2h 29m left
 ● fix-login-timeout
   asks you a question

 ○ fix-token-refresh
   #42 for your review

 ● feat-export-csv
   working · 12m
```

```bash
coh sidebar            # shows the lines herdr's config needs, and changes nothing
coh sidebar --write    # adds them, and keeps a backup of the config
```

A config with `[ui]`, sidebar or `[theme.custom]` settings of its own is left alone, and you
get the lines to add by hand. With several machines, run it on each. Red and yellow are
written as your theme has them now: after you change the theme, change them there too. A config
with the lines of an earlier co-herdr only gets what's new in them: run `coh sidebar --write`
again after an update.

With these lines, the report also sets the filter of herdr's agents list, called `active`, and
sets it again every minute, in place of any other you choose there.

The report sends these second lines, without tokens, so about 15 seconds after it stops, the
lines and the leads that work go away, and the list only has the agents that herdr itself sees waiting. With several coordinators in a repo, one
report sends for all, and another takes over when it stops. If you had the stages of an
earlier co-herdr in the sidebar, they still work with their old lines.

A new lead's workspace is named like its agent and its folder, `fix-login-timeout` for the
branch `fix/login-timeout`. The sidebar is narrow, so short names read best there.

## The skills

Each skill is a folder with a `SKILL.md`, plus scripts for the parts that must
be exact. Claude Code loads the skill when the task calls for it. The
coordinator role tells it when. Only `coh` is yours to type, and `/coh settings` and
`/coh kickoff` use the skills of that name. The others aren't in your `/` menu.

| Skill | What it's for | The exact part |
|---|---|---|
| [**coh-kickoff**](skills/coh-kickoff/SKILL.md) | Start a topic's lead, or a lead's worker, and brief it well | `start-lead.sh`, `start-worker.sh`, `brief.md`, `lead.md`, `worker-brief.md` |
| [**coh-watch**](skills/coh-watch/SKILL.md) | Wait for a lead, a worker or a CI run without polling, pass an answer on, and pick lost waits up again | `wait-agent.sh`, `watch-ci.sh`, `answer.sh`, `may-merge.sh`, `quiet.sh` |
| [**coh-review**](skills/coh-review/SKILL.md) | How a lead has its diff reviewed, as much as you set: a skim, a full review, or none | the reviewer brief |
| [**coh-cleanup**](skills/coh-cleanup/SKILL.md) | Remove worktrees once nothing is open in them | `sweep.sh`, `sweep-loop.sh` |
| [**coh-settings**](skills/coh-settings/SKILL.md) | See and change how the coordinator works in a project | `settings.sh` |
| [**coh**](skills/coh/SKILL.md) | Start or bring back the project's coordinator, show a pane of its dashboard, or get to the settings or a kickoff. Only for you to type, so no session has it in its context | `start.sh` |

The scripts below are the agents': you don't need to run them.

### coh-kickoff

```bash
start-lead.sh fix/login-timeout --setup 'npm ci'
herdr agent prompt fix-login-timeout "$(cat brief.md)"
```

`start-lead.sh` does four things:
1. Fetches the repo.
2. Creates a worktree on `fix/login-timeout` from the latest default branch.
3. Runs your setup in it. A new worktree has no `node_modules`, `.venv` or
   `.env`.
4. Starts the lead, named `fix-login-timeout`, in the first tab, on the project's
   `Worker model:` if you set one. `--model opus` picks one for this topic.

`brief.md` is the template for the brief. It quotes you word for word, and says
what's decided and what done looks like. `lead.md` holds what's the same for every
lead, which each one reads itself, so the coordinator doesn't write it out each time.

A lead opens a worker the same way, in a tab of its own worktree. It counts toward
the `Workers:` limit, as leads do, and can't open more. It can implement its part, and commits only its own files:

```bash
start-worker.sh tests          # tab "tests", worker fix-login-timeout-tests
```

`start-helper.sh` and `wait-worker.sh` are old names of `start-worker.sh` and
`wait-agent.sh`, kept so that sessions already running go on working.

### coh-watch

```bash
wait-agent.sh fix-login-timeout            # returns: blocked, or settled
wait-agent.sh fix-login-timeout --commit   # ...and whether it has committed, with a clean tree
wait-agent.sh fix-login-timeout --next     # ...it was blocked, and has gone on since
watch-ci.sh fix/login-timeout               # returns: fix/login-timeout 3f2a1c9 success 812345
answer.sh fix-login-timeout 'yes, 30 s'      # it was blocked on a question: your answer, passed on
may-merge.sh fix/login-timeout 3f2a1c9      # yes, or what's in the way: your review, a hold, CI, new commits
quiet.sh                                    # every lead: read it, or wait for it
```

The waits run in the background, and the coordinator acts when they return. They
are the only signal: leads and workers send no messages. A lead ends its turn with its
report, and puts what matters for good in the pull request.
`wait-agent.sh` also waits out an agent's own background jobs, so "I'll let
you know when the run ends" doesn't count as finished. `watch-ci.sh` goes
through `gh run list`, which works even with tokens that can't read
`gh pr checks`.

A wait can get lost when the coordinator restarts or its conversation is
compacted. So at those moments it runs `quiet.sh`, reads the leads whose turn is
over, and waits again for the others.

### coh-review

By default (`--review skim`), the lead has a fresh reviewer skim its diff. It
hasn't seen the lead's reasoning, so it isn't anchored on it. It reports only major
flaws, security problems, private data leaking into the repo, and docs that
contradict the code, in under 150 words. `thorough` runs a full code review
instead, and `none` leaves the review to you. The skill holds the briefs, and
how to act on what comes back. The pull request lists each finding with its fix,
and the coordinator checks that before it merges or hands over.

### coh-cleanup

```bash
sweep.sh                       # every topic's worktree in this repo, with a verdict
sweep.sh --remove w4D w4E      # remove those still "done": worktree, agents, branches
sweep-loop.sh                  # remove what's "done" every hour, until the session ends
```

| verdict | meaning |
|---|---|
| `done` | everything is in the default branch, or in its merged pull request |
| `keep` | an open pull request, a working or blocked agent, a background job, uncommitted files, a hold, or a branch with nothing committed yet |
| `ask` | commits in no merged pull request, so only you can say they're abandoned |

The coordinator sweeps after every merge and at each start. In between,
`sweep-loop.sh` does it every hour. It's a plain script, so it costs no tokens. It
leaves alone any worktree with a tab whose agent is working or blocked. A worktree
stays only while something in it is open, including anything that waits on you.

## Your settings, per project

The first time a coordinator starts in a project, it asks you four things,
with the defaults marked. Or set them with flags when you start it in a terminal, and it
won't ask:

| flag | values | default |
|---|---|---|
| `--review` | `skim`: a fresh reviewer, major problems only · `thorough`: a full code review · `none`: you review it yourself | `skim` |
| `--merge` | `you`: you review and merge on GitHub · `me`: the coordinator merges once review and CI pass | `you` |
| `--prs` | `single`: one pull request per task · `stacked`: small ones, each built on the last, for teams that review actively. A GitHub stack where the repo allows it, else a plain chain of bases | `single` |
| `--permissions` | `auto`: ordinary steps run, risky ones are checked · `manual`: you approve each step · `acceptEdits`: edits run, commands ask. The coordinator, the leads and their workers all get it | `auto` |
| `--workers` | how many leads and their workers together, despite the name, may be busy at once; the coordinator queues the rest. Your dial between speed and tokens: lower it when you're near your usage limit | none |
| `--compact-at` | the size in tokens that the coordinator's chat is summarized at: `100k`, the lowest Claude Code takes, or more. It overrides your own `/autocompact` there, and a change needs a restart of the coordinator. Only the coordinator's, not the leads', their workers' or general's. It won't ask about this one | not set: your own `/autocompact` decides |
| `--animations` | `on` or `off`: whether the report and usage panes move. It won't ask about this one | `on` |
| `--worker-model` | `auto`: the coordinator picks for each task, Sonnet for clear, mechanical work and Opus for the rest · or one model for all leads and their workers, such as `sonnet` or `opus`. It won't ask about this one | Claude Code's default |

Change any of them later: type `/coh settings` in Claude to see them and pick new
values, tell the coordinator, start it again with a flag, or edit the file. Everything else, tell the coordinator once,
and it holds for that project from then on:
"merge it yourself after CI", "two at a time at most", "run `make setup` in new
worktrees". It writes each one as a line in
`~/.claude/co-herdr/projects/<repo>.md` and tells you what it added.
An instruction for one task ("skip the review here") counts for that task
only, and isn't written down.

You can read the settings file in a minute. Keep it in your own dotfiles if you like,
so every machine gets it. Rules for your whole team belong in the repo's
`CLAUDE.md` instead.

### Fewer tokens

A long chat costs tokens on every turn, so the coordinator keeps little in its own:
- **It starts light.** About 23,000 tokens instead of 43,000, by going without what
  its role never uses:
  - artifacts: it can't publish or edit claude.ai pages. Ask the general session or a lead;
  - the tools `Workflow`, `ReportFindings` and `ScheduleWakeup`, so `/loop` there needs an interval;
  - the subagents `Plan`, `claude-code-guide` and `statusline-setup`;
  - the descriptions of Claude Code's and claude.ai's own skills, like `code-review` or
    `docs`. It sees their names, and they work when you ask for them.

  Paper, your connectors and your own skills stay. Its subagents go without the same
  tools; leads, workers, the general session and your own sessions keep everything. The
  list is `lighter` in `bin/coh`.
- **It can compact early.** Unless you set `Compact at`, your own `/autocompact` decides
  when Claude Code summarizes the chat, as in any session. Set, it overrides `/autocompact`
  in the coordinator's session, and a change needs a restart of the coordinator. The chat
  is then summarized a little before that size: about 67,000 tokens in for `100k`. Your
  settings files, the leads, their workers and the general session keep what you have.
- **Nothing important is only in the chat.** Lasting rules are in the settings file, a
  topic's decisions in its pull request, and ideas and open questions in a "Next up"
  list in the settings file. Say "put that on next up", or "what's next up?".
- **Diffs and logs stay out of it.** Subagents read them and return a few lines.

## What's in here

```
bin/coh                  starts a coordinator: Remote Control, the role, its own worktree
bin/resume.sh            brings coordinators back after a restart of herdr
bin/version.sh           coh --version and coh update
roles/coordinator.md     the coordinator's role, loaded as its system prompt
dashboard/               the panes beside a coordinator (in src/, in Rust), and the status line that saves the limits
agents/                  what is special about Claude Code, and how to add another agent
skills/coh-kickoff/      start and brief a lead or a worker
skills/coh-watch/        wait for leads, workers and CI, pass an answer on
skills/coh-review/       a fresh skim of every diff
skills/coh-cleanup/      remove finished worktrees
skills/coh-settings/     see and change a project's settings
skills/coh/              /coh: start or bring back the project's coordinator, show a pane, settings, kickoff
release/release.sh       checks a version's tag, writes the notes, and publishes the release, in CI
install.sh               links it all into ~/.local/bin and ~/.claude, and gets the panes' program
```

Installed, it's linked into three places:
- `~/.claude/co-herdr/`: the role, the dashboard, your settings per project
  in `projects/`, and what the scripts remember in `state/`;
- `~/.claude/skills/`: the skills;
- `~/.local/bin/coh`: the command.

The report and usage panes run a small program, `dashboard/bin/coh-panes-<checksum>` in the clone.
You don't need Rust: `install.sh` downloads the one for your machine (a Mac or Linux, on
ARM or x86-64) from this repo's releases and checks it against the checksum there. It's named after a checksum
of its own sources, so every commit has the one that belongs to it, not only a release: CI
publishes a new one within minutes when a change on `main` touches those sources. If there is none for you,
`install.sh` and the panes say what to do. Everything else in co-herdr works without it.

## Permissions

Coordinators, leads and workers run in Claude Code's `auto` permission mode by
default. Ordinary steps run without asking, and risky ones are checked or
blocked. `--permissions manual` suits a repo where a person must approve each
step. Skipping the checks altogether (`--dangerously-skip-permissions`) isn't
offered, on purpose. A coordinator reaches your phone, pushes and merges, and
reads untrusted text all day: pull request comments, web pages, agents'
reports. Claude Code recommends skipping the checks only in sandboxes with no
internet access.

## Remote Control

Leads and workers get no Remote Control, so they never reach your phone: their
coordinator does. Keep `remoteControlAtStartup` set to `false` in
`~/.claude/settings.json`. The `coh` command turns Remote Control on
for coordinators only.

## Checks

For working on co-herdr itself, in a terminal:

```bash
tests/run.sh          # ShellCheck, the lints and tests of the Rust, then the tests of it all
tests/run.sh sweep    # one test file: tests/test-sweep.sh
```

It needs `git`, `jq`, `python3`, `shellcheck` and `cargo` ([Rust](https://rustup.rs)). After a change of
the panes' program, it builds it (`dashboard/build.sh`), and your clone's panes run that one. The tests use a fake `herdr` and `gh`
and a temp home folder, so they touch nothing of yours. CI runs the same
command on every pull request and on `main`.

```bash
tests/perf.sh                       # what the report and usage panes cost, in two minutes
tests/perf.sh --main <checkout>     # the same, beside those of main
```

CI runs this one on pull requests too, as the job `perf`, with the numbers on the run's
summary page. With 20 made-up topics, it counts what the panes redraw and write, the
commands they start and what they send to herdr, and fails over a limit in `tests/perf.py`.
Without animations, nothing may be redrawn when nothing changes. Nor may usage while its tab is
hidden; the report stays up to date there, within the same limits. With animations, a shown pane
has limits of its own, and a hidden one those without. CPU time and memory are only shown beside
those of `main`, as they change from run to run. It runs the panes from outside, so it
can't see what herdr itself spends on drawing them.

### Making a release

A version is a tag like `v0.2.0` on a commit of `main`, higher than the last release. In a terminal, in the clone:

```bash
git fetch origin
release/release.sh notes v0.2.0 origin/main    # optional: the notes it will have
git tag v0.2.0 origin/main
git push origin v0.2.0
```

CI then checks the tag, runs all the checks on that commit, waits for its panes' program, and creates the
release. The notes are the titles of the pull requests merged since the last release: `feat:` under
Added, `fix:` under Fixed, the rest under Other. So a good title is all a change needs.

If anything fails, there is no release. If it was a hiccup, run the failed jobs again. If it needs a fix,
merge that and tag the next number: a tag without a release never counts, and what it had is in the
next one's notes.

## License

MIT. See [LICENSE](LICENSE).
