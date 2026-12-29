# Settings

You set things once, for all your projects. A project only has a setting of its own where it differs.

- Nothing has to be set. What you don't set has a default, and nobody asks you for it: another Claude reviews each change,
  each task gets one pull request, and nothing is merged until you say so.
- Who merges only counts in the project you set it for. So a coordinator never merges in a new project because you allowed
  it in another one.
- "Review more thoroughly" changes it for all projects, and "review more thoroughly in this project" only there. The
  coordinator says which of the two it did.

So there are three ways to change one: say it in the chat, flip it in the table, or start a coordinator with a flag, which
sets it for that project alone. `coh help init` lists the flags in short.

What a project says the same as all others isn't kept there, so it isn't pinned: change it for all projects, and that
project follows. Only who merges always stays with the project.

## The table

`coh settings` in a terminal shows what counts in the project of the folder you're in, or outside a project what counts
for all of them:

```
Settings for  website   all projects

  Review               ‹ thorough ›             this project · others: skim
  Merge                ‹ the coordinator ›      this project
  PRs                  ‹ single ›               all projects
  Permissions          ‹ auto ›                 default
  Busy at once         ‹ 3 ›                    all projects

  Coordinator  tool      Claude Code
▌              model   ‹ default (opus) ›
               effort  ‹ default (xhigh) ›
  …

  default  fable  opus  sonnet  haiku  other…
  The model of the coordinator, the one you talk to. default: whatever Claude Code is set to.
  Counts once the coordinator restarts: close its Claude, then run coh resume in a terminal.

  ↑↓ choose   ←→ change   enter type a model   tab all projects   q done
```

- **Choose a row and flip its value.** It's saved at once, and counts from when the last line of the help says. With the
  mouse, click an arrow, or a value below the table.
- **`tab` goes between this project and all projects.** What you change is what the title says: blue is this project,
  purple is all of them. The right column says where each value is from.
- **`enter` on a model lets you type one** that isn't in the list, also with an effort behind it: `opus xhigh`.
- **`u` takes the last change back**, and pressed again the one before, until you close the table. What someone else has
  changed since, such as the coordinator, stays.
- **`default` is what Claude Code itself is set to**, and in brackets what that is now, if Claude Code says it.
- **Tool** has nothing to choose yet: only Claude Code works so far.

Your rules are below it, only to read. To change one, tell the coordinator.

The first `coh init` of a project shows the table before it starts anything: Enter starts with what it shows, `q` starts
nothing.

In Claude, `/coh settings` posts the same as a list, also for your phone, and in the coordinator's session it opens the
table in a pane below the chat. `coh settings --once` prints it.

## What you can set

| Flag | Values | Default |
|---|---|---|
| `--review` | `skim`: a fresh reviewer, major problems only · `thorough`: a full code review · `none`: no agent reviews, you do | `skim` |
| `--merge` | `you`: you review and merge on GitHub, or tell the coordinator to · `coordinator`: it merges by itself, once review and CI pass | `you` |
| `--prs` | `single`: one pull request per topic · `stacked`: small ones, each built on the last, for teams that review actively. A GitHub stack where the repo allows it, else a plain chain. The GitHub stack needs `gh extension install github/gh-stack` | `single` |
| `--permissions` | `auto`, `manual` or `acceptEdits`: see [Permissions](#permissions) | `auto` |
| `--busy-at-once` | how many leads and workers together may work at the same time. Topics beyond that are [queued](dashboard.md#waiting-and-queued). Lower it when you're near your usage limit | no limit |
| `--coordinator-model` | the coordinator's model and, after it, the effort: `sonnet`, `'opus xhigh'`. See [Models and effort](#models-and-effort) | Claude Code's own default |
| `--lead-model` | the same for leads · or `auto`: picked for each topic, Sonnet for clear, mechanical work and Opus for the rest | Claude Code's own default |
| `--worker-model` | the same for workers, or `auto` | Claude Code's own default |
| `--compact-at` | the size in tokens at which the coordinator's chat is summarized: `100k`, the lowest Claude Code takes, or more. See [Fewer tokens](#fewer-tokens) | your own `/autocompact` decides |
| `--animations` | `on` or `off`: whether the report and usage panes move | `on` |
| `--message-color` | `theme`: your own messages get a background that fits herdr's theme · `blue`, `teal`, `purple`, `amber`, or one of these with `-light` · `off`. See [Your messages in color](#your-messages-in-color) | `off` |

One setting has no flag: `Resume`. It's `on`: when herdr has restarted, a project's coordinator and general session [come back by
themselves](commands.md#after-a-restart), if they were running. To turn that off, tell the coordinator, for this project or for all.

Anything else, tell the coordinator once, and it holds from then on: "write pull requests in English" for all projects, "run
`make setup` in new worktrees here" for one. It tells you what it wrote down. An instruction for one task, such as "skip
the review here", counts for that task only. Rules for your whole team belong in the repo's `CLAUDE.md` instead.

An idea or an open question isn't a rule: those go on the project's "Next up" list. To take a rule out again, say so.

## What goes first

When two things you said pull apart, the first of these counts:

1. what you say now, for the task it's about;
2. your settings;
3. your rules, a project's own before those for all;
4. the repo's `CLAUDE.md`, and then the coordinator's defaults.

- **A rule about one kind of case is an exception.** If the coordinator merges and you said "ask me before anything with
  payments is merged", it asks before those, and merges the rest.
- **A broad rule changes no setting.** If you merge, "don't wait for my approval" lets it work on, but not merge.
- **Showing you something isn't asking for your approval.** If the coordinator merges, it shows you a design or a text if you
  or a rule want that, and goes on. It waits if you want to see it *before* something, such as "before it goes in", or
  if you say that you want to review a topic yourself. What you said is kept with the topic's branch, in your words.
- **If you merge, it merges nothing until you say so**, and keeps those words too. "Looks good" isn't that, "merge it" is.

How much is reviewed, who merges and what kind of pull requests you want count from the next decision, also in a long
chat: the coordinator sees the ones in force each time a lead finishes, and before each merge. Before a merge it reads
your rules again too.

## Where it all is

In `~/.config/heel`, or `heel` in `$XDG_CONFIG_HOME` if you set that, in plain text that you can read and edit. co-herdr will
be called Heel, and the folder has that name already, so that your files move only once.

| File | What is in it |
|---|---|
| `settings.md` | your settings and rules for all projects |
| `projects/<project>.md` | the settings of one project, where it differs, and who merges there |
| `projects/notes/<project>.md` | its own rules, and its "Next up" list of ideas and open questions |

For each setting, the project's own line counts, else the one in `settings.md`, else the default. For example, with this
`settings.md`:

```markdown
- Review: skim
- PRs: single
- Workers: 3
```

and this `projects/website.md`:

```markdown
- Merge: me
- Review: thorough
```

website is reviewed thoroughly and its coordinator merges. It opens single pull requests, with three leads at most, like
all others.

Two things have a shorter name in the files: "Busy at once" is `Workers`, and `me` for `Merge` is the coordinator.

### In a repo of your own

To have the same settings on every machine, keep `settings.md` in your dotfiles and link to it. `projects/` can be a link
too, as a whole folder. co-herdr writes to what the link leads to, and leaves the link.

```bash
mkdir -p ~/.config/heel
ln -sfn ~/dotfiles/co-herdr.md ~/.config/heel/settings.md
ln -sfn ~/dotfiles/co-herdr-projects ~/.config/heel/projects
```

If `projects/` is a folder with settings already, move them to your repo and remove it first: `ln` would make the link inside
it, where it doesn't count.

Until January 2027 the folder was `~/.claude/co-herdr`. An update moves it, with your links as they are, and leaves a link
there. So a script of yours that makes its links at the old place goes on working, before or after co-herdr is installed.
When you get to it, write `~/.config/heel` there instead of `~/.claude/co-herdr`. That's all there is to change. If the
script deletes the old folder and makes it anew, run `coh update` after it, which makes one of the two again.

If the repo has all of `~/.config`, leave out `heel/state`, `heel/coordinator.md` and `heel/dashboard`: these are links that
the installer makes on each machine. If it has all of `~/.claude`, the update moves the files out of it: commit that, add
them where the repo keeps `~/.config`, and leave out `.claude/co-herdr`, which is such a link too.

### From before there was a shared file

Each project had all of its settings, rules and ideas in `projects/<project>.md`. An update leaves the settings there, so
everything goes on as it was, and moves the rules and the "Next up" list to `projects/notes/`. It takes a setting out of a
project only once `settings.md` says the same, and never who merges. The file as it was is in `backup/projects/`. If
several machines share these files, update co-herdr on all of them.

## Models and effort

The coordinator, the leads and the workers can each have a model and an effort of their own. Say it in the chat: "leads on
opus xhigh", "workers on sonnet", "the coordinator at high effort". In the files that is a line each, and what you leave
out stays the default:

```markdown
- Coordinator effort: high
- Lead model: opus
- Lead effort: xhigh
- Worker model: sonnet
```

- **Not set** means Claude Code's own default: the model you picked with `/model`, at its own effort. `default` says the same, for a
  project that shouldn't follow the setting for all projects.
- **The model and the effort count each by itself.** If all projects have leads on `opus` at `xhigh`, and one project says
  `Lead model: sonnet`, its leads run on Sonnet at `xhigh`.
- **`auto`**, for the model of leads and workers: it's picked for each topic. For one topic you can also just say so: "take Opus at
  max effort for this one".
- **They count from the next start of each**: leads and workers when they are started, the coordinator once it's restarted. For that,
  close its Claude, and run `coh resume` in a terminal. The general session always has your default. After a restart of herdr, herdr itself
  brings leads and workers back, and without their effort: they go on at the default one.

co-herdr passes on what you write as it is, so everything that `claude --model` and `claude --effort` take works: `opus`, a full
model name, `low` to `max`. It asks Claude Code what becomes of it, when you set it and at each start:

- An effort that Claude Code doesn't have is refused. If it's in a file all the same, no lead or worker starts with
  it, and the coordinator starts without it and says so. Claude Code itself would go on at its default without a word.
- A model without effort levels, such as Haiku 4.5, runs without one, and you're told.
- If `CLAUDE_CODE_EFFORT_LEVEL` is set in your shell or in Claude Code's settings, it beats every effort here. You're told that too.
- One thing Claude Code doesn't say: a model that has fewer levels, such as Opus 4.6 without `xhigh`, runs at the next one below.

A coordinator that is resumed without a model of its own goes on with the one its conversation had. So after you take the setting
out, pick the model once in its chat with `/model`: press `s` there to change it for that session alone.

Until January 2027, `Worker model` was for leads too. So that your leads keep the model they had, a file with a `Worker model` and no
line for `Lead model` still means both. The update writes the `Lead model` down in each such file, and keeps the file as it was in
`backup/`. From then on you change each by itself. An empty `Lead model:` beside a `Worker model` says that leads have none of their own
there: leave it, and write one too if you set a `Worker model` by hand.

**If several machines share these files, update co-herdr on all of them.** An older version takes a project's lines for
models and efforts that it doesn't know for rules of yours, and moves them to the project's notes. There they no longer count, also
after its update, and the project's `Worker model` is for leads again. Set them once more then, and take them off your rules. It
also drops a project's `Worker model` that is the same as for all projects, and the leads there then follow the `Lead model` for all.

## Permissions

The coordinator, the leads and the workers run in the same Claude Code permission mode:

- `auto`: ordinary steps run without asking, and risky ones are checked or blocked. That can also be a merge,
  where the coordinator merges, as Claude Code goes by what was said in the chat. The coordinator then tells you, and asks.
- `manual`: a person approves each step.
- `acceptEdits`: edits to files run, and commands ask.

A change counts from the next start of each session.

Skipping the checks altogether (`--dangerously-skip-permissions`) isn't offered, on purpose. A coordinator reaches your
phone, pushes and merges, and reads untrusted text all day: pull request comments, web pages, agents' reports. Claude
Code recommends skipping the checks only in sandboxes without internet access.

## Your messages in color

In a long chat, what you wrote and what Claude answered look much alike. With `Message color` set, your messages get a
colored background, and the replies wrap at 90 columns, in every chat of the project: the coordinator, the general
session, leads and workers. Not in the Claude app.

- `theme` goes by herdr's theme, such as `tokyo-night` or `nord`: a clear tint of its blue, which Claude's own accent
  gets too. Change herdr's theme, and open chats follow within seconds while a report pane is on the screen, within a
  minute while it's only open in a hidden tab, or else when the next session starts. A pane from before the update that
  brought this doesn't do it: press Ctrl-C in it and run `coh layout`. With a theme that switches between light and dark,
  or the theme `terminal`, it goes by your terminal, as a pane last heard it from there.
- `blue`, `teal`, `purple` and `amber` are fixed, for a dark terminal; `blue-light`, `teal-light`, `purple-light` and
  `amber-light` for a light one.
- `off` leaves Claude Code as you have it.

Turning it on or off, or picking another value, counts from the next start of each session. Your settings files aren't
changed. With a color, these sessions use Claude Code's plain dark or light theme with it. So a Claude Code theme
of your own, or a colorblind-friendly one, doesn't show there.

The background of the window is your terminal's, and herdr can't set it. For a window that matches as a whole, choose
the same theme in your terminal's own settings: most have Tokyo Night, Nord and Catppuccin, or can import them.

The colors are Claude Code themes in `~/.claude/themes`, named `co-herdr-<color>.json`. co-herdr writes the one for
`theme`, `co-herdr-theme.json`, itself. If you had a file of that name, it's kept beside it as
`co-herdr-theme.json.before-co-herdr`. Open panes keep that theme up to date also after you turn the setting off, as chats
that are open still use it. Once none does, you can delete the file.

## Your phone

Only the coordinator and the general session use Claude Code's Remote Control, which puts them in the Claude app. Leads
and workers never reach your phone: their coordinator does. For that, keep `remoteControlAtStartup` set to `false` in
`~/.claude/settings.json`. Workers also run with Claude Code's notifications off.

## Fewer tokens

A long chat costs tokens on every turn, so the coordinator keeps little in its own:

- **It starts light**, without what its role never uses:
  - artifacts: it can't publish or edit claude.ai pages. Ask the general session or a lead;
  - the tools `Workflow`, `ReportFindings` and `ScheduleWakeup`, so `/loop` there needs an interval;
  - the subagents `Plan`, `claude-code-guide` and `statusline-setup`;
  - the descriptions of Claude Code's and claude.ai's own skills, such as `code-review` or `docs`. It sees their names,
    and they work when you ask for them.

  Your connectors and your own skills stay. Its subagents go without the same tools. Leads, workers and the general
  session keep everything. The list is `agent_lighter` in [`agents/claude.sh`](../agents/claude.sh).
- **It can summarize early.** With `Compact at` set, its chat is summarized a little before that size, about 67,000
  tokens in for `100k`. That overrides your own `/autocompact` in the coordinator's session, and only there. A change
  needs a restart of the coordinator.
- **Nothing important is only in the chat.** Lasting rules are in your settings, and a topic's decisions in its pull
  request. Ideas and open questions are on the project's "Next up" list: say "put that on next up", or "what's
  next up?".
- **Diffs and logs stay out of it.** Subagents read them and return a few lines.
