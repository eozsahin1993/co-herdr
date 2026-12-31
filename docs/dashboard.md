# The dashboard

Every new coordinator opens with two panes beside it:

```
┌───────────────────────────┬──────────────────┐
│                           │ report           │
│                           │                  │
│ Claude, the coordinator   │                  │
│                           │                  │
│                           ├──────────────────┤
│                           │ usage            │
└───────────────────────────┴──────────────────┘
```

They are plain programs that run on your computer, so they cost no tokens.

## The report

```
website 3 open · 1 recently merged   1 needs you

                                    work    PR      CI      review  merged
▌ ! fix-login-timeout  needs you    ◉───────○───────○───────○───────○  4m
    asks: Keep people signed in for 30 days?
▌ ✓ fix-token-refresh  your review  ●━━━━━━━●━━━━━━━●━━━━━━━●───────○  1h 35m  #42
    Refresh the token before it runs out
▌ ▸ feat-export-csv    working      ◉━━━━━━━○───────○───────○───────○  12m  +2
    CSV export of the orders

merged
  ✓ #41  fix: keep the session after a restart
```

One row per topic: [its status](#what-a-row-says), how far it is, for how long its lead has been at that since the report
first saw it, its pull request, and `+2` for two workers. Under it, if there's room, is the title Claude gave the session, what it asks you, or
[what it handed over](#what-a-row-says). It can only show the question if herdr's hook for Claude Code is there: `herdr integration install claude`. A worker that waits
for an answer shows on its lead's row.

Click a topic to go to its lead in herdr, and an underlined `#42` to open that pull request. If the lead is gone, the
whole row opens the pull request. Where it opens depends on where you sit:

- **At the computer the report runs on**: in your browser.
- **At another one**, with `herdr --remote`, a saved machine, or herdr started over SSH: herdr can't open a browser there
  for the report. So the click copies the address to your clipboard, and for 15 seconds the report says
  `copied: https://…`, or `copied the address` in a narrow pane. If your terminal passes on Ctrl-click, that on the
  number or on the address opens it in your browser right away. On the number of a topic that is working, it only
  copies while animations are on.
- **Both are attached**: herdr doesn't say who clicked, so it does both.

If you started herdr in an SSH session, your terminal has to allow programs to copy (OSC 52), and Ctrl-click opens the
page at the other end: use the address in the report.

As the report takes the mouse for this, you can't select its text with it: `heel report --once` prints it in a shell,
where you can.

What waits on you comes first: blocked topics in red, then a teal `your review` for pull requests that wait on your
own review, once the coordinator has checked them. With `Merge: you` that's every one until you say it can be merged, else
only those on branches you said you'd review. Then those you have on hold. Topics that [can't start yet](#waiting-and-queued)
are at the end. The last ten merged pull requests
are below, as far as there's room. Topics that don't fit are counted in a last line.

It asks herdr every 5 seconds and GitHub every 2 minutes, also while its tab is hidden. After a push from this computer it
asks GitHub at once, and says `CI running` until GitHub has that commit.

If your GitHub token can't read a pull request's checks, CI is what the workflow runs of its last commit say: running
while any of them runs, and failed if any failed. If it can't read those either, CI is a highlighted `?`.

### The steps

The bar has the steps that your project has, the same for all its topics:

| Your project | Steps |
|---|---|
| on GitHub, with CI | work, PR, CI, review, merged |
| on GitHub, without CI | work, PR, review, merged |
| not on GitHub | work, review, merged |

It fills from left to right. So a review that was done before CI passed only shows once CI has.

- **CI**: a project has it if a workflow on its default branch runs for pull requests, or for pushes to any branch. CI from
  elsewhere is known by the checks it leaves on pull requests. Of several runs of a workflow for the same commit, only
  the last one counts, as for a merge.
- **review** is full once agents have reviewed the branch's last commit, or the pull request is approved on GitHub. A new
  commit empties it again, until that is reviewed too, at the latest in the coordinator's final check. Both commits are in
  the repo's git settings, as `branch.<branch>.coordReviewed` and `coordChecked`. With `Review: none` no agent fills it: the
  review is yours alone.
- **Not on GitHub**: the title says so, and git tells the rest. Work is done once the lead has stopped and something is
  committed, and merged once all of that is in the default branch, on the remote or in your clone. The list of merged
  ones has the last commit of each merge. A squashed one can't be told from any other commit. A GitHub Enterprise that `gh`
  isn't logged in to looks the same: `gh` doesn't know then that it's one.

If GitHub can't be read just now, the steps stay, and the title says `gh can't read GitHub`.

### What a row says

The first of these that is true:

| | |
|---|---|
| `needs you` | the lead asks you something, or a worker of its does |
| `reviewing` | a fresh reviewer looks at the lead's change, or the coordinator does its final check |
| `fixing CI` | CI failed on the last commit, and the lead is at work, or a worker of its |
| `running tests` | the lead, or a worker of its, runs the project's tests |
| `working` | the lead is at work on anything else, or a worker of its is |
| `stuck` | the lead's turn is over, and it handed over that it can't go on by itself. That's for the coordinator first, which asks you if it has to. Not if the topic is `on hold`, `your review`, `waiting` or `to merge` |
| `CI running` | the lead's turn is over, and CI still runs, whatever its workers do |
| `CI failed` | CI failed, and nobody works on it |
| `CI not run` | CI was cancelled before it began, and nobody works on it |
| `on hold` | the lead is done, and you have the topic on hold |
| `your review` | the lead is done, the last commit passed the final check, and you merge it or say when |
| `waiting` | the lead's turn is over, and the topic waits until another one is merged: [see below](#waiting-and-queued) |
| `to check` | the lead is done, and the last commit hasn't passed the coordinator's final check: that's still open, or it found something and the coordinator sends it back |
| `to merge` | the lead is done, the last commit passed the final check, and the coordinator merges it. A new commit takes it back to `to check` |
| `done`, `idle` | the lead's turn is over, and there's no pull request yet |
| `no agent` | the lead is gone |
| `queued` | it hasn't begun, as there's no place for it: [see below](#waiting-and-queued) |

Below a row is what the lead asks, or the title of its session while it works. Once it has [handed over](how-it-works.md#waiting),
it's its line for you, or what is in its way if it's `stuck`. That's in the lead's own words, so it's in quotes and in grey, behind
`its lead:`. It's gone as soon as the lead goes on or ends, or the branch has another commit. `stuck` also stays while the lead hasn't
read yet what the coordinator answered. Once the topic is merged, it's only `stuck` if the lead handed that over after the merge.
Without GitHub nobody knows when that was, so there it's `stuck` again only once the branch has a new commit.

Only `stuck` depends on an agent saying so. If a topic is `stuck`, `to check`, `to merge`, `waiting` or `queued` and no coordinator runs, the title says so.

That a review runs, the report knows from the script that every reviewer reads the change with, `review.sh` of the heel-review
skill. It puts a label on the lead's pane in herdr, one for each review, with the process of the agent whose reviewer it
is. A hook of Claude Code takes it off when the reviewer ends. The report believes it only while that process lives, so
after a crash it's gone at the next look. A reviewer that doesn't use the script doesn't show, and counts for nothing: the
row says `to check`, and `may-merge.sh` says no. Sessions that started before the hook was there, and other kinds of agents,
end it with a command that the script gives them. If they don't, it stays as long as they run, two hours at most.

That tests run, the report sees by itself, in the list of processes on this computer: what a lead or a worker runs is there
below it, also in the background, and also after its turn is over. So it's gone as soon as the tests are, whatever ended
them. It looks every 5 seconds, and goes by the command:

- **Known**: test programs such as `pytest`, `jest` or `rspec`, `test` in tools such as `cargo`, `go` or `npm`, tasks named
  `test`, `check`, `verify` or `ci`, such as `make check`, and scripts that are named so or are in a folder `tests`. In a
  container or over `ssh` too, if the command itself says so.
- **Missed**, so the row says `working`: a script whose name doesn't tell, tests on another computer or in a service, tests
  that an agent runs through a tool such as a browser, and those that are over before the next look.
- **Not counted**: tests that wait for changes, such as `jest --watch`, as they never end. One that the report can't tell, as
  its command doesn't say so, counts for as long as it runs. But once the last commit is checked, the row says whose turn it
  is, whatever still runs.

CI that was cancelled before it began, for example as no runner ever came, didn't fail and didn't pass either: its stage is
a `⊘`. Start it again with `gh run rerun <run id>`. A run that was cancelled half-way counts as failed, as GitHub also
cancels what takes too long.

### Waiting and queued

Two gray rows say why a topic stands still:

```
▌ · feat-export-api    waiting      ◉───────○───────○───────○───────○  2h 10m
    for feat-orders-table
▌ · fix-late-emails    queued       ○───────○───────○───────○───────○  12m
    limited by Busy at once (5)
```

**`waiting`**: it needs the work of another topic of this project, named below it. The coordinator sets that, when you say so
or when it sees it. It ends by itself:

| The other topic | The row |
|---|---|
| is merged: on GitHub, in any of its ways, or with git and a push. Only a squash without GitHub looks like any other commit: then tell the coordinator | back to what it was, with `feat-orders-table is merged, so it can go on` below it. The coordinator is told, until this branch has that work |
| is merged into another topic's branch, as in a stack | still `waiting`, until that is in the default branch |
| is closed without a merge | `waiting`, `for feat-orders-table, closed without a merge`. The coordinator asks you |
| is dropped, and its branch is gone | `waiting`, `for feat-orders-table, whose branch is gone`. The same |
| is renamed | `waiting`, with the new name |

A topic that is merged or closed already can't be waited for, nor can the default branch. It's kept with the branch in the repo's git settings, as `branch.<branch>.coordWaits`, so it outlasts a restart. Until it ends,
the coordinator doesn't merge this one either.

**`queued`**: you gave the coordinator a topic while as many agents as [`Busy at once`](settings.md#what-you-can-set) allows were
busy. It has no worktree and no agent yet, only its row. Its whole brief, with your words, is kept in a file on this computer,
`~/.config/heel/state/queue.<number>.json`, so neither a restart nor a summarized chat loses it. The number is in the repo's
git settings, as `coord.queue`. The script that
starts a lead puts it there by itself. Once there's a place, the row says so, and the coordinator starts the first one, from what is the
latest `main` by then. To have one sooner, or not at all, tell the coordinator.

It gets to know of a place when a lead ends its turn or is gone, when it cleans up, and when it changes the limit for you. If you change
the limit yourself in the table of settings, tell it: the table says which topic can start.

## The usage

```
Claude limits updated 2m ago

 5 hours ███████████▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒  37%  resets in 2h 29m

 week    ███████████████████▒▒▒▒▒▒▒▒▒▒▒  64%  resets in 2d 7h

tokens today

● export-csv          ██████████████████████████████   5.7M
  login-timeout       ████████████                     2.3M

  ██ chat re-read (cheap)   █ new and written   ● active
```

How much of your plan's limits is used, and the tokens each topic used today, its workers' included. If the limits are in
[herdr's own bar](#the-look-of-herdr-itself), they aren't here.

The tokens are counted from Claude Code's logs on this computer, and only the counts are taken from those. Claude Code
gives the plan limits only to a status line, and only on a Claude subscription. So coordinators, leads and workers start
with a small one that saves the numbers. It's passed with `claude --settings`: your settings files aren't changed, and a
status line of your own still shows.

It reads both once a minute while its tab is shown, and again within seconds when you open it. A tab that only a second
screen shows counts as hidden, as herdr has one focus for all screens: there it's every 10 minutes.

## Colors and animations

A color means the same here as in herdr's sidebar:

| Color | Means | In the report |
|---|---|---|
| yellow | agents or CI are busy | working, running tests, reviewing, fixing CI, CI running |
| red | stuck | needs you, stuck, CI failed |
| teal | finished, take a look | done, your review |
| green | idle | idle |
| grey | none of these | to check, to merge, on hold, waiting, queued, no agent, CI not run |

The stages run from blue to pink: that's how far a topic is, not its status.

All colors are those of your herdr theme, with what you set in `[theme.custom]`. How they follow a change:

- **In herdr's settings**, pick another theme: the panes, [herdr's sidebar](#the-look-of-herdr-itself) and
  [your messages](settings.md#your-messages-in-color) all have it within seconds. herdr then also turns off `auto_switch`,
  its own switch between a light and a dark theme.
- **In herdr's config file**, the panes and your messages follow within seconds too. herdr itself, so also its sidebar,
  keeps the old colors until you run `herdr server reload-config`.
- **When your terminal turns light or dark**, everything follows that has its colors from there: with `auto_switch`, the
  theme `terminal`, or a color set by its name.

What can't follow:

- **The red `stuck` in herdr's agents list**: herdr takes only a fixed color for such words. It's one that can be read on each
  of its themes, light and dark. To have another, change it in herdr's config: `heel update` leaves it.
- **The dots in herdr's bar**, 🟢 🟡 🔴: herdr takes no colors there, so these are characters with colors of their own.
- **A herdr theme that is newer than your Heel**: the panes use your terminal's colors, and the report names the theme.
  `heel update` brings its colors, once a version has them.
- **Someone at another computer**, with `herdr --remote` and another theme there: they see herdr's sidebar in their own
  theme, and the panes in the one of the computer the panes run on.

A working topic has a spinner, and light runs along the stage it's on. What waits on you stands still. Only the drawing
moves: nothing is read more often for it, and it stops while the tab is hidden. To have it all stand still, set
`Animations: off`, or tell the coordinator. Open panes follow within seconds.

## In any terminal

```bash
heel report
heel usage --once    # print it once
heel settings        # a table to change the settings in
```

They work in any folder of the project, and in its coordinator's workspace. For a project without a repository, the
report lists the agents beside the coordinator, so it only works there.

## On the phone

You can't see panes there. So type `/heel report` in the coordinator's session, or ask "what did I miss?". You get the
same as a list, and the pane opens again if it was closed:

```
**website** · 3 open · 1 needs you

- **fix-login-timeout**: needs you for 4m · no pull request yet
- **fix-token-refresh**: your review for 1h 35m · #42 CI passed · its lead: `"People stay signed in when they come back."`
- **feat-export-csv**: working for 12m · no pull request yet · +2 workers

**Merged**
- #41 fix: keep the session after a restart

**For you, after a merge**
- in a terminal, git pull in ~/code/website and run make setup (#41)

**Next up**
- Dark mode: wait for the new icons?
```

The last two come from the project's ["Next up" list](settings.md#where-it-all-is), where the coordinator keeps them. `/heel usage`
does the same for the limits and tokens. In another Claude session, such as a lead's, no pane opens and you get just the
list.

## If a pane is missing

If you closed a pane, herdr's server restarted, or your coordinator is older than the dashboard, run this in a terminal
in the coordinator's workspace. The coordinator also does it itself, each time it starts and after its chat is summarized:

```bash
heel layout          # the report and the usage
heel layout report   # only that one
```

It opens the panes that are missing, and starts the report and the usage again where they fell back to a shell. It goes
by the panes' names, so keep those. Panes of your own, and any pane where something else runs or may be typed, stay as
they are. It knows an empty prompt only by the usual look of zsh, bash or Oh My Zsh: at any other, it says what to run
there. In the folder of another coordinator, as after a `cd` there, it's about that one's panes, and says so. If you
moved things so that a missing pane has no clear place, it says so and opens none.

For a shell in the coordinator's folder, split a pane with herdr's own keys.

## The look of herdr itself

Optional: a calmer sidebar and bar in herdr, to go with the dashboard. It's only herdr's own settings, so its keys, tabs
and windows work as always.

```
 agents                  active         🟢 5h ▰▰▰▰▱▱▱▱▱▱ 37% · 2h 29m left
 ● fix-login-timeout · website
   asks you a question

 ○ fix-signup-form · shop
   #42 for your review

 ○ feat-dark-mode · website
   #38 stuck

 ● feat-export-csv · website
   working · 12m
```

- **Machines**: only names, in a narrow sidebar.
- **Agents**: what waits on you, and on a second line for what, in the color of its dot: red, or for a review teal, and
  green once you have looked at that agent. A worker that waits shows under its topic's name, and a click goes to its
  question. Below that, the leads that have handed over and that the coordinator has to go on with: first the ones that are stuck,
  `#38 stuck` in red, then `#42 ready`. The dot of a stuck one is teal or green, as herdr only knows that its turn is over. And
  then those that work, with for how long, by the minute. Everything else is only under Machines.
- **Projects**: the list has the leads of all projects, so each has its project behind its name. If both don't fit, the
  project is cut to what the name leaves, but never below its first letters: `feat-order-history-p… · sho…`. That goes by
  `sidebar_width` in herdr's config: with a sidebar you dragged wider, it stays cut. A session that isn't Heel's has
  only its name.
- **No machines in the agents list**: herdr can only name the machine on every row from another one, also when all your
  leads are there. If you want that, put this behind `"$project"` in herdr's config, and `heel update` leaves it there:
  `{ token = "machine", rules = [{ equals = "Local", hide = true }] }`. Without the rule, your own rows say `Local`.
- **The bar**: both plan limits at the right of the tabs, with the time that's left. The dot turns yellow at 60% and red
  at 85%.
- **The panes** have their names in their frames.

```bash
heel sidebar           # shows the lines herdr's config needs, and changes nothing
heel sidebar --write   # adds them, and keeps a backup of the config
```

A config with `[ui]`, sidebar or `[theme.custom]` settings of its own is left alone, and you get the lines to add by hand.
With several machines, run it on each. If the lines of an earlier Heel are there, with fixed colors, or without the
project or the row for a stuck lead, `heel update` puts them right once and keeps a backup. With the project, the sidebar gets 32
columns, if it still has our earlier 28. It changes no other line, and none of ours that you changed. If those still have the fixed
colors, it says what to put there. Until the row for a stuck lead is there, only the report says that one is stuck. If you take
that row out, or put the lines in by hand without the comment above them, it isn't added: `heel sidebar` says what to put where.

All this comes from the report. While it runs, it sets the filter of herdr's agents list, called `active`, again every
minute, in place of any other you choose there. About 15 seconds after it stops, the second lines and the leads that
work go away, and the list only has the agents that herdr itself sees waiting. With several coordinators in a repo, one report sends
for all, and another takes over when it stops. If you had the stages of an earlier Heel in the sidebar, they still
work with their old lines.

## The order in herdr's sidebar

Each project's group reads general, coordinator, then the topics. `heel <name>`, `heel init`, `heel resume` and each new
topic put it back in that order, and other projects keep their place. herdr can't move worktrees by hand, so this goes
through its socket, tested with herdr 0.9.5. If it can't be done, nothing else is affected.
