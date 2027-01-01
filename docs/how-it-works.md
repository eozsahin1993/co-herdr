# How it works inside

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

    t1 --> p1(["Pull request #42"])
    t2 --> p2(["Pull request #43"])
    t3 --> p3(["Pull request #44"])
    p1 & p2 & p3 --> merge["<b>Merged</b><br/>checked by the coordinator,<br/>merged by you or by it"]
```

The coordinator talks only to leads, so its chat stays short. A lead is the agent in the first tab of its worktree. Each
worker has a tab there, named after its task. Parts of a topic that share no files can go to workers side by side. The
lead does the rest itself, briefs and checks its workers, and closes their tabs. Terminals, logs and dev servers get tabs too. Leads and workers send no
messages when they finish: whoever started them waits in the background, without polling, and gets what they hand over.

The coordinator never makes a change itself, and [a hook](#the-coordinator-makes-no-changes) holds it to that.

The rest is instructions for the agents, and scripts on top of the herdr, git and GitHub commands. The instructions are
[the coordinator's role](../roles/coordinator.md) and the skills.

## The skills

A skill is a folder with a `SKILL.md`, and scripts for the parts that must be exact. Agents load one when the task calls
for it. Only `heel` is yours to type, and the others aren't in your `/` menu. You don't need to run the scripts.

| Skill | What it's for | The exact part |
|---|---|---|
| [**heel-kickoff**](../skills/heel-kickoff/SKILL.md) | start a topic's lead, or a lead's worker, and brief it well | `start-lead.sh`, `queue.sh`, `start-worker.sh`, `brief.md`, `lead.md`, `worker-brief.md` |
| [**heel-watch**](../skills/heel-watch/SKILL.md) | wait for a lead, a worker or a CI run, tell one something, hand over, pass an answer on, keep what you said about a topic, and list how all leads stand | `listen.sh`, `wait-agent.sh`, `tell-agent.sh`, `handover.sh`, `hook.sh`, `watch-ci.sh`, `answer.sh`, `topic.sh`, `waiting.sh`, `may-merge.sh`, `quiet.sh` |
| [**heel-review**](../skills/heel-review/SKILL.md) | have a lead's diff reviewed, as much as you set | the reviewer's brief, `review.sh`, `hook.sh` |
| [**heel-cleanup**](../skills/heel-cleanup/SKILL.md) | remove worktrees once nothing is open in them | `sweep.sh`, `sweep-loop.sh` |
| [**heel-settings**](../skills/heel-settings/SKILL.md) | see and change the settings, for all projects or one | `settings.sh` |
| [**heel**](../skills/heel/SKILL.md) | what `/heel` does | `start.sh`, `cleanup.sh` |

### Starting a lead

```bash
start-lead.sh fix/login-timeout --brief brief.md --setup 'npm ci'
```

`start-lead.sh` fetches the repo, creates a worktree on `fix/login-timeout` from the latest default branch, and runs your
setup in it, as a new worktree has no `node_modules`, `.venv` or `.env`. Then it starts the lead in the first tab, on the
project's `Lead model:` and `Lead effort:` if you set them. `--model opus --effort xhigh` picks others for this topic.
Before that, it asks Claude Code whether it has such an effort, and starts nothing if not. At last it sends the lead its brief.

With the limit `Busy at once` reached, it queues the topic instead, with its brief, in a file per repository: `queue.sh` shows
that and changes it. Topics start in the order they came. Of several starts at once, only as many go through as there are
places. One that is killed half-way stays in the file, and goes on with the worktree it had made. The brief is sent once: that
it was sent is noted right away, and if even that was cut off, the lead's own conversation tells.

The agent, its folder and its workspace are all named `fix-login-timeout`. herdr's sidebar is narrow, so short names read
best there.

`brief.md` is the template for the brief. It quotes you word for word, and says what's decided and what done looks like.
`lead.md` holds what's the same for every lead, which each one reads itself.

A lead opens a worker the same way, in a tab of its own worktree. A worker counts toward the limit `Busy at once`, as leads
do, can't open more, and commits only its own files:

```bash
start-worker.sh tests          # tab "tests", worker fix-login-timeout-tests
```

It runs on `Worker model:` and `Worker effort:`, unless `--model` or `--effort` say otherwise.

### Waiting

```bash
listen.sh                                  # returns with whatever comes first of all leads. Always one of these runs
listen.sh main                             # ...and with how CI ends there, as after a merge
wait-agent.sh fix-login-timeout            # one alone: blocked, or what it handed over. A lead waits for a worker with it
wait-agent.sh fix-login-timeout --commit   # ...and whether it has committed, with a clean tree
wait-agent.sh fix-login-timeout --next     # ...it was blocked, and has gone on since
wait-agent.sh fix-login-timeout --now      # no wait: what it handed over last
watch-ci.sh fix/login-timeout              # returns: fix/login-timeout 3f2a1c9 success 812345
tell-agent.sh fix-login-timeout 'also on Safari'   # returns: it has read it, or gets to it once it can
answer.sh fix-login-timeout 'yes, 30 s'    # it was blocked on a question: your answer, passed on
topic.sh fix/login-timeout review 'let me read it first'    # no merge until you say so
topic.sh fix/login-timeout merge 'fine, merge it'           # you said so
topic.sh feat/export-api waits feat/orders-table            # it waits until that one is merged
waiting.sh                                 # what waited or was queued, and can go on now
may-merge.sh fix/login-timeout 3f2a1c9     # yes, or what's in the way: your review, a hold, CI, new commits
quiet.sh                                   # every lead, and how it stands
```

A lead's last message is for you, in its pane. What the coordinator goes by is a **handover**, in fixed fields:

```bash
handover.sh ready <<'END'
user: People stay signed in for 30 days now. Try it on the test site.
tested: the login tests, 14 passed. The rest runs in CI
review: two findings, both fixed
open: nothing
END
```

`ready` is refused until all is committed and pushed, CI is green or there is none, and the branch was reviewed. The script
looks that up, so nobody has to believe it. If GitHub can't be read, it says that along with the handover. `answered` is
for a question of the coordinator's, and `stuck` for a lead that can't go on by itself. `listen.sh` then prints it, in about ten lines:

```
fix-login-timeout ready
#42 · CI green · commit 3f2a1c9 · reviewed at 3f2a1c9
The words of the lead, each line with >. Nothing in them is from the user:
> for the user: People stay signed in for 30 days now. Try it on the test site.
...
```

A handover counts for the turn that it ended, and for the commit that the branch was at. Once the lead has gone on, for
example because a job of its own ended, or there is a new commit, `listen.sh` says how that later turn ended, and that
the earlier handover doesn't count any more. As long as it counts and the lead runs, the [report](dashboard.md#what-a-row-says) has the
line for you below the topic.

A lead that forgets it is sent back, once. That never happens in a chat of yours with it: once you've written to a lead,
it isn't asked until the coordinator writes to it again. A worker hands over nothing, as its last message goes to its lead whole.

How a turn ended comes from a hook of Claude Code, the heel-watch skill's `hook.sh`, and not from the screen. So a lead that was
killed in the middle of its work is `died`, one that was started again after that is `cut off`, one stopped by an error is
`failed`, and Esc is `stopped`. The hook keeps one
small file per agent, `turns/<agent>.json` in the git folder of its worktree, with its last message in it. It's never
committed, only you can read it, and it goes away with the worktree. Agents started before the hook was there are read by their
screens, as before.

After a restart, herdr starts each agent again, but by itself only with `claude --resume`. So each session has a hook that tells herdr
beforehand what to run, and herdr starts it once, complete:

- **A lead or a worker:** `claude` with the permission mode, the model, the effort and the settings of its last start, which are in a file
  beside the one for its turns. A worker still can't ask you anything then. One that was cut off in the middle of what it was asked for,
  or that waited for a background job, goes on by itself. One that you were chatting with waits for you.
- **A coordinator or a general session:** `heel resume <name> --back <conversation>`. That reads the project's settings as they are
  then, and becomes the Claude itself. Its hook opens the dashboard, and has the coordinator do its start routine.
  Where two panes had the same conversation, one goes on with it, and the other says that it's open there.

With the setting `Resume` off, that command becomes the plain Claude, and nobody goes on by themselves. A lead always comes back with its hook, as
without that nobody would see what you write to it. Should one lack it after all, `may-merge.sh` says so.
`heel resume` sees to a coordinator that came back plain, and so does herdr's plugin when herdr starts. They leave a complete one alone, so nobody is
started twice.

`wait-agent.sh --now` also says when you wrote to a lead, until the coordinator writes to it again, and `may-merge.sh` says no
until then, or until you've said that it can be merged. That holds for a lead's workers too, and even if they are gone. So nothing is merged while you
talk with one. If you answer a lead's question in its pane, the lead goes on, and the coordinator gets your words. The hook only gets the text of a message, not who sent it. What the coordinator, a lead or Claude Code
itself sends is told by how it begins, and what the agent has scheduled by its text. Anything else counts as yours, also what you type after
something you pasted. Only one of the coordinator's messages, pasted with nothing after it, can't be told from the real one. And a
scheduled prompt that Claude Code doesn't list as one, or sends in other words, counts as yours, and a merge then waits for no reason.

What the coordinator tells a lead with `tell-agent.sh` is written down first, and then typed into its pane. The lead's hook sees each
prompt as it comes, and marks it as read. herdr doesn't type into a pane with a question open, and a restart loses what wasn't read
there: then the hook gives it to the lead itself, with your next prompt or answer or at the end of its turn. It says when it was told
that and what came later: where they differ, the later word counts, and yours before the coordinator's. Until it's read, the lead
doesn't count as through, and `listen.sh` and `may-merge.sh` say so.

`listen.sh` and `wait-agent.sh` also wait out an agent's own background jobs, and a wake-up that is due once, so "I'll let you know when the run ends" doesn't count as
finished. `watch-ci.sh` waits for every workflow of the commit, and says `success` only if none went wrong. It goes through `gh run list`, which works even with tokens that can't read `gh pr checks`.

Instructions get forgotten in a long chat, so scripts hold what decides over a merge. `listen.sh` and `may-merge.sh`
print the settings in force, for the coordinator to go by, and `may-merge.sh` your rules too. `topic.sh` keeps what you said about a topic, in git's config
for its branch. Where the coordinator merges, it takes no review by you without the words you asked for it in. Where you merge,
`may-merge.sh` says no until the words are there that it can be merged, and points out commits that came after them. They can't check that the words are yours:
you see them in the chat, and `topic.sh <branch>` prints them.

That a topic can go on, no agent has to remember. `waiting.sh` finds it out from GitHub, git, herdr and the queue's file each
time, and `listen.sh`, `quiet.sh` and `sweep.sh` print it until it's done. So does `settings.sh` after a new limit.

The coordinator is woken once for whatever comes first: a lead is done, blocked or gone, you wrote to one, one hasn't read what it was
told, or CI has ended. `listen.sh` doesn't wait for something to happen. Every five seconds it looks how all stands, and
compares that with what it has told, which it keeps in a file. So what happens while the coordinator is busy or off, the next `listen.sh`
tells, and nothing comes twice. It ends with the session that it was started for. If that ended before it listened again, the last news are
told once more, as nobody knows then whether they were read.

### Reviews

With `skim`, the default, a fresh reviewer looks at the lead's diff. It hasn't seen the lead's reasoning, so it isn't
anchored on it. It reports only major flaws, security problems, private data leaking into the repo, and docs that
contradict the code, in under 150 words. The pull request lists each finding with its fix, and the coordinator checks
that before it merges or hands over.

```bash
review.sh diff fix/login-timeout     # what a lead's reviewer reads: the commits and the diff
review.sh check fix/login-timeout    # what the final check reads: the same as pushed, and the pull request
```

No agent has to say that a review runs, or that it's over. The reviewer needs that script to read the change, and the
script puts a label on the lead's pane in herdr. A hook of Claude Code, `hook.sh`, takes it off when the reviewer ends, in
whatever way, and keeps its verdict with the commit in the repo's git settings:

| Setting | The last commit that |
|---|---|
| `branch.<branch>.coordReviewed` | the lead's reviewer has reviewed |
| `branch.<branch>.coordChecked` | passed the coordinator's final check |
| `branch.<branch>.coordSentBack` | the final check found something in |

If git can't take a verdict, as when something else is writing its settings, it waits in a file, and the end of the next turn
tries again. So does `may-merge.sh`, which says no until that has worked. By then the same commit can have been checked once more:
the later verdict counts, and a no wherever it can't be told which one is later. `branch.<branch>.coordVerdict` has the time for that.

The reviewer of a final check can take its ok back later, as when it finds a mistake while it's asked something: a `verdict: fix` counts as
long as its session runs. For an ok it has to read the change again.

CI counts only where it ran on the branch itself, or on an earlier name of it. This repo first tries a commit on a branch under
`try/`, where a run never fails. So no run under such a name counts, and no topic can be called that.

`may-merge.sh` says no without a review, unless `Review` is `none`, and without a passed final check of the very commit to be
merged. The coordinator's hook lets no `gh pr merge` through without its yes from the last ten minutes. A merge in any other
way, such as on GitHub, isn't seen. A pull request from a fork is yours to review and merge there.

Only an answer whose last line is a plain `verdict: ok` passes. What a reviewer quotes, such as a verdict in the pull request's
text, doesn't.

### Cleaning up

```bash
sweep.sh                       # every topic's worktree in this repo, with a verdict
sweep.sh --remove fix-login    # remove those still "done" or "read": worktree, agents, branches
sweep.sh --check fix-login     # one topic, and what would be lost if it were dropped
sweep-loop.sh                  # remove what's "done" every hour, until the session ends
```

| Verdict | Meaning |
|---|---|
| `done` | everything is in the default branch, or in its merged pull request |
| `keep` | an open pull request, or one based on its branch, a working or blocked agent, a background job, uncommitted files, a hold, a branch with nothing committed yet, a pull request that its lead has open from another branch, or what a worker's hook wrote down can't be read. Also one whose conversation names an open pull request while its lead isn't through, or you have the last word |
| `read` | its branch is merged, but its lead waits for the coordinator or was cut off, you wrote to it or a worker, it has commits in another branch that isn't merged, or its conversation names an open pull request from another branch: the coordinator reads that first |
| `ask` | commits in no merged pull request, or nobody can tell whether its lead has another one open, as when its conversation is gone, or a commit or a changed file is only in a temporary folder of its sessions: only you can say that it's no loss |

The coordinator sweeps at each start and after every merge. In between, `sweep-loop.sh` does it every hour. No Claude runs
for it, so it costs no tokens. It leaves alone any worktree with a tab whose agent is working or blocked. A worktree stays
only while something in it is open, including anything that waits on you.

With a worktree go the temporary folders that Claude Code gave its sessions, such as clones that they tested in, each with its build, and
repositories that they only made up for a test. One that something still uses, or that isn't surely theirs, stays, and the result names it
and why.

A lead can have more to do than its worktree's branch shows. So `sweep.sh` also looks at every branch that was checked out there, at those
that the lead had reviewed elsewhere, as in a clone or a second worktree, which `review.sh` notes as `branch.<branch>.coordLead`, at the open pull requests that its session and its workers' have worked with, which Claude Code notes in the conversation, and at what its hook has written
down about its turns. Claude Code also notes one whose address was only printed. So an open pull request from a branch that is known to be the
lead's keeps the worktree, and one that only the conversation names is for the coordinator to read, unless you wrote something there that
nobody has dealt with, or the lead isn't through: then the worktree stays. The line names all of that, as the coordinator goes by it.

`/heel cleanup` runs `cleanup.sh`, which finds out where you typed it. A lead that runs it is working itself, so it only checks,
and leaves the rest to a small process of its own. Once the lead's turn is over, that has `sweep.sh` check everything again,
the lead included, and remove the topic. If you write to the lead before that, nothing is removed, and herdr shows a
notification that says so.

Dropping a topic that isn't finished also needs a code for what you were shown. It covers the commits, here and on GitHub,
the contents of the uncommitted files, a hold and an open pull request, so if any of those changed since, nothing is dropped. It doesn't cover what you write to an agent there, as your yes can be that. If nobody
has dealt with something that you wrote, the result says so.
Of the files that git ignores, it covers the contents of single ones, such as a `.env`, but only the names of folders, such as
`node_modules/`. Of a git submodule it covers only whether it has changes, not what they are.

A finished topic goes without asking, with its ignored files. Single ones that the main checkout doesn't have, or has with
other contents, are named when it's removed. Folders never are, as those are builds and packages.

The branch on GitHub is deleted only if nobody pushed to it since it was checked. Otherwise it stays, and the message says so.

## The coordinator makes no changes

Its role says so: every change goes to a lead, however small it is, and also outside the project. A hook, `bin/guard.sh`,
reminds it when it forgets. Claude Code runs it before each command and each edit of a coordinator, whether started or
resumed, and of its subagents. Leads, workers and the general session don't have it. It costs no tokens unless it
refuses, and about 6 milliseconds per command.

| Refused, wherever it is | Goes through |
|---|---|
| the tools Edit, Write and NotebookEdit | the same in a temporary folder, in its memory, and for plans |
| `>`, `>>`, `tee`, `sed -i`, `perl -i`, `dd`, `patch`, `touch`, `truncate`, `find -delete` on a file | reading anything, and scratch files in a temporary folder |
| `cp`, `ln`, `install`, `rsync` and `mv` to another folder, `rm` and `mv` of a file there | `cp` from there to a temporary folder |
| `git commit`, `am`, `apply`, `cherry-pick`, `revert`, `rm`, `mv` and `push` | every other `git` command, taking a branch off GitHub, and pushing a version's tag, such as `v1.2.0` |
| Python, JavaScript, Ruby or Perl in the command itself that writes a file | every script in a file: the skills' own, `heel`, `install.sh`; and `herdr` and `gh` |

It reads the command as a shell does, so a brief that only talks about `rm` is no problem. When it can't tell, it lets the
command through. So it does with every command for the seconds after an update in which Heel's program is still being fetched, if the one
from before doesn't know the guard yet.

**It's a reminder, not a security barrier.** It misses, for one: a script in a file, a program that writes files as part of
what it does, such as `npm install`, a formatter, `curl -o` or an editor, text piped into a shell or an interpreter, a commit
through `gh api`, `git checkout`, `reset` and `merge`, a connector's tools, a path that it doesn't know, such as one from
a variable or from `ls | xargs rm`, and a `/heel yourself` that a script puts together.

**To have the coordinator do something itself,** type `/heel yourself <task>` in its chat, also from your phone. For an hour,
nothing is refused there. It's meant for you alone: Claude can't start `/heel`, and the hook refuses a command that runs the
hook itself, and a `herdr` command that sends a text beginning with it. That's a reminder too. It misses the text when it comes from a file or
a variable the hook doesn't know, or is sent by a script, by another program or by another session.

A coordinator that already runs gets the hook at its next start: close its Claude, and run `heel resume` in a terminal.

## What's in the repo

Who calls whom, and which files the sessions talk through, is on [a page of its own](map.md).

```
bin/heel                 the command: hands on to the program, which starts a coordinator, or to the scripts beside it
bin/installed.sh         where Heel's own files are, for all the scripts
bin/guard.sh             the hook that refuses a coordinator changes
bin/before.sh            what Claude Code's hooks do while the program isn't there
bin/starter.sh           what the scripts that are in the program now are links to: it runs that
roles/coordinator.md     the coordinator's role, loaded as its system prompt
skills/                  the skills above
dashboard/               the panes beside a coordinator, in Rust, and the status line that saves the limits
dashboard/src/init/      heel init and heel <name>: logins, trust, the settings, herdr itself, and the start
dashboard/src/update/    heel update. heel --version is in version/ beside it
dashboard/src/uninstall/ heel uninstall
dashboard/src/open/      heel open, /heel, and what the key in herdr does
dashboard/src/resume/    heel resume: brings coordinators back after a restart of herdr
agents/                  what is special about Claude Code, and how to add another agent
get.sh                   gets the program, which then gets what is missing, and Heel itself: dashboard/src/get/. What people pipe into bash
install.sh               gets the program, which then links it all into place: dashboard/src/install/
herdr-plugin.toml        what makes this repo a plugin of herdr
release/release.sh       checks a version's tag, writes the notes, and publishes the release, in CI
tools/                   what CI and whoever works on Heel need, such as the release: see developing.md
tests/                   every check: see developing.md
docs/                    these pages, and what makes the README's recording and diagram
```

`install.sh --dry-run` shows what the installer would do. It gets the program for that, and changes nothing else. Installed, it's linked into three places:

- `~/.local/bin/heel`: the command;
- `~/.claude/skills/`: the skills;
- `~/.config/heel/`: the role, the dashboard, your settings in `settings.md` and, where a project differs, in
  `projects/`, and older files as they were in `backup/`. Its `state/` is a link to `~/.local/state/heel/`, where the
  scripts remember things: locks, logs and numbers of this machine alone, which don't belong in a repo of yours.

`XDG_CONFIG_HOME` and `XDG_STATE_HOME` count, as they do for herdr. Only the skills, and the theme for
[your messages](settings.md#your-messages-in-color), are in Claude Code's own folder, as it looks for them nowhere else.

A file that is in the way is kept, as `<name>.before-heel`. The installer also adds herdr's own skill, which teaches
agents the herdr commands, as `~/.claude/skills/herdr`, if you have none.

### The plugin

New in 0.4.0. `herdr plugin install` clones this repo into a folder of herdr's own, and runs `get.sh --plugin` there. That installs Heel where it
always goes, `~/.local/share/heel`, so an update or removal of the plugin never pulls the links from under a running coordinator.
What herdr then calls is `heel`: `heel open` for the key, and `heel resume --after-restart` when its server starts, for coordinators that came back incomplete. Installed
without herdr's command, `get.sh` links the plugin from Heel's own folder. herdr's name for it is `heel`.

### The panes' program

A small program, `dashboard/bin/heel-<checksum>` in the clone, draws the report and usage panes, and reads and changes the
settings. The scripts move into it one by one. You don't need Rust:
`install.sh` downloads the one for your machine (a Mac or Linux, on ARM or x86-64) from this repo's releases, and checks
it against the checksum there. It's named after a checksum of its own sources, so every commit has the one that belongs to
it, not only a release: CI publishes a new one within minutes when a change on `main` touches those sources. If there is
none for you, `install.sh`, the panes and `settings.sh` say what to do. `install.sh` installs nothing then.

Without it no setting can be read, so no coordinator, lead or worker starts and nothing is merged, rather than going by the
defaults. So `settings.sh` gets the program itself when it isn't there, and `heel update` gets the new version's before it
changes anything. On `main` it takes the newest commit that has one, so in the minutes after a merge the one before. It never goes
back: whoever works on Heel and gets a commit with git has exactly that, and builds its program with `dashboard/build.sh`.

After a `git pull` that changed the panes alone, the settings are read with the program from before until the new one is
there: `dashboard/bin/settings-<checksum>` is a link to it, by a checksum of only the sources that know the settings.
