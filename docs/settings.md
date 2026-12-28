# Settings

You set things once, for all your projects. A project only has a setting of its own where it differs.

- The first coordinator you ever start asks how much to review, what kind of pull requests you want, and how many leads
  may be busy at once. The answers count for all projects, and no other project asks again.
- Who merges is asked once in each project, and only counts there. So a coordinator never merges in a new project because
  you allowed it in another one.
- "Review more thoroughly" changes it for all projects, and "review more thoroughly in this project" only there. The
  coordinator says which of the two it did.

`/coh settings` in Claude shows what counts in a project, in a table with your rules below it, and marks where it differs
from the others. To change something, say it in the chat. `coh settings` in a terminal shows the same for the project of
the folder you're in, or outside a project what counts for all of them. You can also start a coordinator with a flag, which
sets it for that project alone. `coh help init` lists them in short.

What a project says the same as all others isn't kept there, so it isn't pinned: change it for all projects, and that
project follows. Only who merges always stays with the project.

| Flag | Values | Default |
|---|---|---|
| `--review` | `skim`: a fresh reviewer, major problems only · `thorough`: a full code review · `none`: no agent reviews, you do | `skim` |
| `--merge` | `you`: you review and merge on GitHub, or tell the coordinator to · `me`: the coordinator merges once review and CI pass | `you` |
| `--prs` | `single`: one pull request per topic · `stacked`: small ones, each built on the last, for teams that review actively. A GitHub stack where the repo allows it, else a plain chain. The GitHub stack needs `gh extension install github/gh-stack` | `single` |
| `--permissions` | `auto`, `manual` or `acceptEdits`: see [Permissions](#permissions) | `auto` |
| `--workers` | how many leads and workers together may be busy at once. The rest wait. Lower it when you're near your usage limit | no limit |
| `--worker-model` | `auto`: the coordinator picks, Sonnet for clear, mechanical work and Opus for the rest · or one model for all leads and workers, such as `sonnet` or `opus` | Claude Code's default |
| `--compact-at` | the size in tokens at which the coordinator's chat is summarized: `100k`, the lowest Claude Code takes, or more. See [Fewer tokens](#fewer-tokens) | your own `/autocompact` decides |
| `--animations` | `on` or `off`: whether the report and usage panes move | `on` |
| `--message-color` | `theme`: your own messages get a background that fits herdr's theme · `blue`, `teal`, `purple`, `amber`, or one of these with `-light` · `off`. See [Your messages in color](#your-messages-in-color) | `off` |

It doesn't ask about the last four.

Anything else, tell the coordinator once, and it holds from then on: "write pull requests in English" for all projects, "run
`make setup` in new worktrees here" for one. It tells you what it wrote down. An instruction for one task, such as "skip
the review here", counts for that task only. Rules for your whole team belong in the repo's `CLAUDE.md` instead.

## Where it all is

In `~/.claude/co-herdr`, in plain text that you can read and edit:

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

To have the same settings on every machine, keep `settings.md` in your dotfiles and link to it. `projects/` can be a link
too, as a whole folder. co-herdr writes to what the link leads to, and leaves the link.

### From before there was a shared file

Each project had all of its settings, rules and ideas in `projects/<project>.md`. An update leaves the settings there, so
everything goes on as it was, and moves the rules and the "Next up" list to `projects/notes/`. It takes a setting out of a
project only once `settings.md` says the same, and never who merges. The file as it was is in `backup/projects/`. If
several machines share these files, update co-herdr on all of them.

## Permissions

The coordinator, the leads and the workers run in the same Claude Code permission mode:

- `auto`: ordinary steps run without asking, and risky ones are checked or blocked.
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
  brought this doesn't do it: press Ctrl-C in it and run `coh layout`. With a theme that switches between light and dark by itself, it uses the dark one, as the panes do.
  With herdr's theme `terminal`, it's a plain blue for a dark terminal.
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
