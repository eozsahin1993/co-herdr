# Working on Heel

New to the code? [A map of it](map.md) is one page: which part does what, and which files the sessions talk through.

Install from a clone of yours, with its `install.sh --main`: it then stays on `main`, instead of the latest release.

## Checks

In a terminal:

```bash
tests/run.sh          # ShellCheck, the lints and tests of the Rust, then the tests of it all
tests/run.sh install  # one test file: tests/test-install.sh, or tests/checks/install.rs
tests/run.sh run:a_single_check_can_be_run    # one check of it
tests/run.sh --lints  # only ShellCheck and the Rust
```

It needs `git`, `jq`, `python3` and `cargo` ([Rust](https://rustup.rs)), and gets ShellCheck itself. After a change of
the panes' program, it builds it (`dashboard/build.sh`), and your clone's panes run that one. The tests use a made-up `herdr` and `gh`
and a temp home folder, so they touch nothing of yours.

What cargo builds is in `dashboard/target`, about 650 MB, and as much again in `before-push/` there, once Claude has pushed
something. It's without debug info, as on a Mac each build would leave more of that behind: for a debugger, or for the lines in a
backtrace, set `CARGO_PROFILE_DEV_DEBUG=2`. In a copy of the repo that is built only once or twice, `CARGO_INCREMENTAL=0` makes it
100 MB. `cargo clean` in `dashboard/`, and in `tools/` for what builds the checks, removes all of it, also what was built with other
settings, which stays beside it else.

The checks of all test files run side by side, as many as half the cores, or as `HEEL_AT_ONCE` says. So a check may only look at
what is its own, and not, for example, for a process by its name. At the end it names the slowest ones.

What the report shows and sends is checked in Rust, in `dashboard/src/report/tests/`: about 70 checks in one
second. Each one has a world of its own (`dashboard/src/tests/world.rs`), with a made-up herdr, git, `gh` and `ps`, and a clock
that only the test moves: `w.passes(30)` does all that the report does in 30 seconds, at once. A command that the world doesn't
know fails the test. One check compares the made-up git with the real one, so give it what else the report asks git for. A new
check of the report belongs there. What needs the real git is in `git.rs` there, and what needs real processes or a terminal with
clicks in `dashboard/tests/program/`, in `report.rs` and `sidebar.rs`. There, wait for what is expected, and never for a number of
seconds.

**Where it counts what git really does, a test in Rust has the real one**: `World::with_git()` is the same world, with a clone and its
remote in the test's own folder, and git knows nothing there of yours. `w.commit("feat/a")`, `w.push("feat/a")` and the others then
do that in it, and `w.git("merge -q feat/a")` runs anything else. All that the cleanup of topics removes is checked so, in
`dashboard/src/sweep/tests/`. It takes some ten times as long as the made-up one, so use it only for that.

**What only the program itself can show is in `dashboard/tests/program/`**: how it ends, several of them at once, a signal, a pipe that
closes. `Home::new()` is a home folder of its own, with such a clone, the commands of `tests/fakes/` and only the few others that a new
machine has (`TOOLS` in `home.rs`), and `home.heel(&["bar"])` is the program there. `Terminal::open(&home, &["usage"])` is that in a real terminal of 113 columns: `draws("…")` and `shows("…")` wait for
what it's to draw, `types("…")` and `clicks("…")` are the user's, and `ends_by(signal)` says how it leaves the terminal. Where the program goes on with a script of Heel, call
`home.clones_heel()` first: that one is then in the test's folder too, with cargo's program in it. What a test has of its own, its folder, the
clones and the environment, is made in `dashboard/tests/throwaway/`, also for those below. `home.is_installed()` also has the
dashboard where `heel` looks for it, and `home.script("bin/heel", &["layout"])` is one of its scripts. All else belongs beside the code: that
is where a look at it costs nothing.

**What the sources have to keep to is in `dashboard/tests/sources/`**, which only reads them: who may know whom, who asks, and where
colors are from. That takes a second: `cargo test --manifest-path dashboard/Cargo.toml --test sources`.

**The made-up herdr, GitHub and Claude Code are there once**, in `dashboard/src/tests/stand_in/`, for the tests in Rust and in shell. They go by
lists and marks with names: `agents` and `pulls` say what there is, and `gh-down` that GitHub can't be asked. Each name is said in
`herdr.rs`, `github.rs` or `claude.rs` there, where it counts. What they were asked is in `calls`, and what herdr was told in `told`.

| | In Rust | In shell |
|---|---|---|
| kept | in memory, by the test's `World` | in the check's folder `$FAKE` |
| a topic, a pull request | `w.topic("w1", "feat/a", "working")`, `w.open("feat/a", 1, …)` | `workspace w1 …`, `pull open feat/a …` (`tests/lib.sh`) |
| any other one | `w.list("agents").push(…)` | `echo … >>"$FAKE/agents"` |
| something goes wrong | `w.with("gh-down")` | `touch "$FAKE/gh-down"` |
| what was asked | `w.called("gh pr list")` | `called "gh pr list …"` |

**What needs the real thing for the scripts of the skills, and for Heel's hooks, is in `dashboard/tests/real/`**, also in Rust: the program
as a process of its own, those hooks, and the real git, locks and signals. Each `Check::new()` there has the same as a `Home`, always with
a clone of Heel, but for the commands: it has all of your `PATH`, also `curl` and `python3`, which fail in a `Home`. `c.passes("heel topic feat/x hold")` runs it, and
`c.lead("idle")` has a lead with its hook. They go by the same lists and marks, as files in `fake/`. `cargo test --test real <name>`, in
`dashboard/`, runs a few of them. A new test of such a thing belongs there, and what a command says of what there is in the made-up world,
where it takes no time.

All of those and the shell tests run the made-up ones as commands: `tests/fakes/herdr`, `gh` and `claude` call one small program for all, and
`home.herdr_listens()` has it answer at herdr's socket. `tests/stand-in.sh` builds that after a change. It's no part of `heel`. A command or
a request that they don't know fails the test, so give it to them there, and all kinds of tests have it. Only what these tests
have for real is made up for Rust alone: `ps`, the time and, but for a world that has the real one, git, in `world.rs`.

## Before a push

When Claude pushes a branch of this repo, git first runs the quick checks on that commit, and then all checks at GitHub. The push
goes out only if everything has passed, so nothing red gets to a topic's branch. That takes some minutes, so run `git push` in the
background, or give it 10 minutes. One that has passed isn't checked again. Commit nothing on that branch meanwhile: the push is
refused then, as over https git would push the new commit, which nothing has checked.

- **First the quick checks here**, in about a minute, at low priority. By hand it's `tests/before-push.sh`. They
  are the Rust lints and tests if the program or one of Heel's scripts changed, and the checks nearest to the change: first those that
  read the whole repo, then those in a file that is named like what changed, then by the words that a check has in common with the
  changed lines. After a change of the tools, all checks of those (`tools/src/checks/touched.rs`, which has the few names to add to).
  After 35 seconds it begins no more, so on a busy machine it gets to fewer. It says how many of how many.
- **Then all of them at GitHub**, with ShellCheck, on a branch `try/<commit>-<time>` that is gone afterwards (`tests/try.sh`). It starts
  the workflows of any push: the checks, and the install and the panes if something of theirs changed. If one fails, the push is refused with what
  the failed checks said. The run itself never fails there, as GitHub writes a mail for each that does. So look at its jobs. A
  branch that was left by a kill goes with a later push, after an hour. A push to `main`, a tag, and a push to a fork aren't tried.
  No other branch can have a name under `try/`. A try has a commit of its own, on top of the real one and with the same files, as
  GitHub would show what failed there for the real one too, on its pull request.
- **What fails by chance is named.** If a check failed in a try, and passes in the next one of the same files, the push says so.
- **Without network or `gh`** such a push is refused.
- **A message that names this Mac's home folder is refused**, as git writes a path into that of a merge by path: the repo is public. Merge a
  branch by its name.
- **A busy machine holds no push up.** What hasn't finished after 55 seconds is left to GitHub, and named. What fails gets a second try
  by itself, as it may only have been too slow, and is named then too. If that has no time either, the push doesn't go out.
- **On the commit itself**, in a clone that is gone afterwards, with `main` merged in as CI does it. What isn't committed doesn't count.
  A branch without any history in common with `main`, such as one of pictures, goes out as it is.
- **Your own push in a terminal is never held up.** When a session of Claude's begins here, `.claude/settings.json` has
  `tests/before-push.sh --install` put a `pre-push` hook in the clone's `.git/hooks`, for all its worktrees. It lets everything
  through that isn't Claude's. If you have hooks of your own, it leaves them alone, and tells Claude to run the checks by hand. In
  Claude's session, `git push --no-verify` is the way around it, and it's yours, not Claude's.
- **ShellCheck runs only at GitHub**, for a push of Claude's straight to `main` only afterwards, in `main`'s own CI, and here with
  `tests/run.sh --lints`. It has one version in both, as each warns about something else. `tests/shellcheck.sh` gets it once, by its
  checksum, into `~/.cache`. If it can't, the installed one runs, and the lints say so.

## In CI

CI runs all of it at every push to any branch, with or without a pull request: the lints on one machine, and the checks dealt out
over three, with `tests/run.sh --part 0/3` and so on. A new test file, or a new check, needs nothing for that.

- **It checks the branch with `main` merged in**, as `main` was at the push (`tools/src/as_merged.rs`): some mistakes only show there.
  If that can't be merged, the run fails and says so.
- **After a green try nothing runs twice.** The first job of each workflow finds the try of that commit (`tools/src/tried.rs`). If all
  jobs passed there, with the same `main`, the others are skipped, and that job links to the try. If `main` has moved on, or GitHub
  doesn't answer, all runs as usual. So it does for a push without a try, such as your own.
- **A newer push ends the older run** of the same branch, but never one on `main` or for a version.
- **A pull request adds only `perf`.** The rest shows as skipped for it, as it ran at the push. Only one from a fork runs it all.
- **A push that ran nothing** would look green in the pull request, with everything skipped. So `perf` looks for its run first, and
  fails with what to do. That's so for a branch from before this, for `[skip ci]` in any commit of the push, and for a push that
  GitHub lost.

CI builds the program for every machine on Linux, also the ones for the Mac, and publishes them when a change of it
comes to `main` (`panes.yml`). A real Mac only starts both of those for a release, before it's published.

Before it publishes them, `panes.yml` runs the tests in `dashboard/tests/program/` with the one it built for
Linux on ARM. If one fails on `main`, nothing is published, and `install.sh` finds no program for those sources. If it failed by
chance, run it again, and it publishes them after that: `gh run rerun <run> --failed`. If not, fix it on a branch.

**What only this repo needs is a program of its own**, in `tools/`: the release, what the workflows call, and `tests/run.sh` with all that a push goes through. `tools/src/main.rs` says
what there is, and `tools/run.sh <word>` builds and runs it. It uses no crate, as each job of CI builds it first, and one of
them may write to the repo. Its checks are in `tests/checks/`, with a real git in a temp folder and the made-up `gh`: `Check` in
`check.rs` there has what `tests/lib.sh` has for the shell tests, by the same names. A new check of something outside the program belongs there.
`tests/run.sh before-push` runs those of one file, as it does with a shell test.

In `dashboard/src/`, each window has a folder: `report/`, `usage/` and `settings/`. So has each script that has
[moved in](#moving-a-script), such as `quiet/` and `hook/`. In each are the same three, as a file or a folder of files, and `mod.rs`, which only
joins them:

- **`data`** asks and saves: herdr, git, GitHub, files, processes. It gives `logic` what was answered, and writes what comes of it.
  The first three it asks with `ask/`, below.
- **`logic`** decides what is so, and says it as a type, without a color, a sign or a width. What a window shows is its `Facts`.
- **`view`** draws that. It asks nothing, and it only knows what time it is if it's told.

`data` and `mod.rs` may use `logic`, and never the other way round: `logic` asks nothing, not even the time, and goes by what it's
given. So the types of what was answered are in `logic` too, as `logic/testing.rs` in the report, or in `shared/`. In the settings,
`data/editor.rs` reads the files, has `logic/change.rs` make the change, and writes it.

Two folders are for all of them:

- **`ask/`** is the one place that asks herdr, git and GitHub: `ask/herdr.rs`, `ask/git.rs` and `ask/github.rs`. What you need of them
  belongs there, as a function that gives a type. Each command has 30 seconds, or what `run_within` is given. What gives no answer
  is a `Failed`, which says so in one line: `gh pr list: not logged in`. It names a command only by its first words, as the rest can
  be long or private. An answer that isn't what it should be is one too, `Why::Odd`, and never a panic.
  `ask/turns.rs` has the files with the turns of the agents, `ask/queue.rs` the one with the queued topics, and `ask/lock.rs` the
  lock across processes, which is the same as that of `bin/lock.sh`, and the one that an update or an uninstall has on Heel's clone.
  What takes as long as it takes, as the start of an agent, has `run_to_its_end`.
- **`shared/`** has those types: `Topic`, `Agent`, `Pull`, `Checks`, `Turn`, `Handover`, the queue's `Entry`. Each is there once, so
  look there before you make one. Like `logic`, they ask nothing.

Before Heel types a command in a pane, or closes one, it asks `ask/prompt.rs` whether that pane is surely free.

For example, `report/data/remote.rs` gets GitHub's `CHANGES_REQUESTED` for a pull request, `report/logic/topics.rs` makes
`Review::ChangesRequested` of it, and `report/view/` makes that a red ✗ in the pane and "changes requested" in the chat. What a
key does is logic too, and so is the selected row; what moves by itself is the view's. A change of how something looks then
touches only a view. `dashboard/tests/sources/windows.rs` finds what is mixed, also in a new window: that gets such a folder, with a
type that is a `Screen`, and `pane.rs` opens it, for its line in `main.rs`. So that it sees where each name is from, those parts have
no `use super::*`, and no other name for a module, as in `use crate as c`.

A window that stands still must say so. Should a look break off all the same, `whole` in `system.rs` gives `None`, and the window
says that what it shows can be old. A thread for good is started with `every`, `again` or `goes_on` from there, which begin again.
`Breaks` counts for one that nobody would miss, such as for the colors: if it breaks off each time, the window says that too.

What else more than one window uses is beside those folders, and what they draw with is in `ui/`. That knows only the terminal, and
the same test finds what asks, writes or starts anything else there: `colors.rs` reads what the colors go by, `go.rs` does what a
click asks for, and `agents/claude-theme.rs` writes Claude Code's theme. Only what a setting is, and which
value is in force, is in `settings/` for all: `pane.rs` and the report take that from there.

Every color comes from `dashboard/src/ui/theme.rs`, so that it follows herdr's theme: write none anywhere else.
`dashboard/tests/sources/colors.rs` finds one that is. It allows only the red in the lines for herdr's own config, where herdr takes
nothing but a fixed one. A shell script gets them from `"$program" theme`, with `$program` from `dashboard/binary.sh`.

To try something by hand with made-up settings, set `HOME` and `HEEL_ONLY_IN` to a scratch folder, as the tests do, and unset
`XDG_CONFIG_HOME` and `XDG_STATE_HOME`. `heel`, `install.sh` and the skills' scripts then stop with an error rather than use
settings outside it. In a script, do so in its first lines, before any path is made from `HOME`.

Where Heel's own files are is only in `bin/installed.sh`, which a script that needs them sources, and in `dashboard/src/installed.rs` for
the program. A test there holds both to the same.

```bash
tools/run.sh from-nothing           # get.sh and heel init, from nothing to a coordinator that says hello
```

That one is for real, with the downloads, herdr and Claude Code, in a throwaway home with a herdr of its own. Only Claude's
API is a stand-in, and the program is the published one or, after a change of it, what `dashboard/build.sh` has built. It takes about a minute. When something changed that can break it, CI runs it in a clean Debian, and the
tests of `get.sh` and `heel init` with bash 3.2, which is what a Mac has. On a real Mac it only runs for a release, before
that's published. So before such a pull request, run it on a Mac if you have one.

A `Check` of `tests/checks/` has a home folder of its own, and nothing of yours in its environment. With `has_only`, it also has only
named tools on the `PATH`, so that it can't find your `heel`. In shell, `tests/throwaway.sh` does both, and stops if it still finds
another `heel`: source it first, before anything goes by `HOME`.

```bash
tools/run.sh perf                   # what the report and usage panes cost, in two minutes
tools/run.sh perf --main <checkout> # the same, beside those of main
```

It runs the program that the checkout has: after a change of it, `dashboard/build.sh` first.

CI runs this one on pull requests alone, as it compares with their base: as the job `perf`, with the numbers on the run's
summary page. With 20 made-up topics, it counts what the panes redraw and write, the
commands they start and what they send to herdr, and fails over a limit in
`dashboard/src/tests/perf/limits.rs`.
Without animations, nothing may be redrawn when nothing changes. Nor may usage while its tab is
hidden; the report stays up to date there, within the same limits. With animations, a shown pane
has limits of its own, and a hidden one those without. CPU time and memory are only shown beside
those of `main`, as they change from run to run. It runs the panes from outside, so it
can't see what herdr itself spends on drawing them.

## Moving a script

The shell scripts move into the program one after another. `skills/heel-watch/quiet.sh` was the first, and is the example for this:

1. **Give it a folder** in `dashboard/src/`, with `data`, `logic` and `view` as above. Its `mod.rs` has `run`, for a line in
   `main.rs`: `heel quiet`. What it prints is its view. If something fails that it can't go on without, it says so
   in the script's name, and ends with the same status as that.
2. **Ask with `ask/`, and use the types of `shared/`.** What is missing there goes there, for the next script too. One that hasn't moved
   is asked like any other command, or takes over at the end with `go_on_as`.
3. **Leave a link at its path**, to `bin/starter.sh`: open sessions, the skills and Claude Code's hooks know that path. It runs the
   command that is called as the link is, and hands on all that it was given. Its words, its exit status and what it prints stay as
   they were. What stood at the top of the script goes to the top of its `mod.rs`. Starting the program that way costs about 20 ms
   more than by itself, most of it for finding it. If the program isn't there, as after a `git pull`, the starter fetches it, which
   takes a while and can fail. So a hook of Claude Code still has a script of its own, as it has only some seconds and must lose nothing.
   What all three share is in `bin/before.sh`: the program from before goes on, and the new one is fetched beside it. Only if none from
   before knows the command, the script does something itself, and that is as little as can be: it says that nobody knows.
   `heel-watch/hook.sh` leaves a mark for a turn, and `heel-review/hook.sh` has the verdict of a final check count as a no. So a command
   that a hook runs keeps its name, and takes from Claude Code what it took before. Both look for the program that belongs to the commit
   first. `bin/guard.sh` doesn't as long as there is only one: Claude waits for it before each tool.
4. **Move its tests** to `quiet/tests/`, with a `World` each, by the table above. What the world doesn't know of git goes into `world.rs`,
   and into the check in `report/tests/report.rs` that compares it with the real one. What has to do with what git really loses or merges
   has a `World::with_git()`. What needs a hook, real processes or the real git beside them goes to `dashboard/tests/real/quiet.rs`.
5. **Compare before it goes out.** Run the old and the new one on the same made-up worlds, and see that they print the same to the
   last character, and which one is faster.
6. **What other scripts source stays in shell** until the last of them has moved. Until then a test holds both to the same, as
   the one in `installed.rs` does with `bin/installed.sh`.

A [file that sessions talk through](map.md#the-files-that-sessions-talk-through) needs more care, as sessions of an older and of a newer
Heel use it at the same time:

- **Its type is made with `object!` and `words!`** of `shared/kept.rs`, as in `shared/turn.rs`. So a field or a word that a newer
  Heel wrote is no mistake, and is still there after a change. What is missing or odd reads as nothing, and what is odd goes with
  the next change. To change an object, change its fields: a new one in its place, such as the next turn, has nothing of the one
  before.
- **A field can be added.** None may ever mean something else, be of another kind, or go while an older Heel still reads it.
- **It's only changed in one place**, as with `change` in `ask/turns.rs`: one at a time, with the same lock as in shell, and never
  half a file. The lock is the system's own (`flock`), which is free as soon as its process ends. Never one that is taken away after some
  time: on a slow computer two have it then, and a change is lost. Only `state/limits.json` has none: each session writes all of it,
  with numbers it was just told.
- **A turn that a hook can't write down isn't dropped in silence:** it leaves a mark beside the file, and everyone who reads that says that
  nobody knows, until the next change. One that only waits for the program says so in the name of its mark. The program then writes that
  down as of the time of the mark, after what came before it: two that wait at once may get the program in any order.
- **Test it from both sides:** what the shell writes and the program reads, the other way round, and both at once.

## Adding a setting

A setting is one of two things:

- **It says what the user wants, and works with any tool**: `Review: thorough`, `Workers: 3`.
- **Or its value is passed on to the tool as it is**, without translating or checking names here: `Lead model: opus`. What that
  becomes is up to the tool's file in [`agents/`](../agents/README.md), and a value only goes to the tool it was written for.

What only one tool has belongs in that tool's own settings, not here. The settings are listed in
`dashboard/src/settings/logic/catalog.rs`: give a new one a name in `Key` there, and the compiler says what else it needs, such as its
values, the words for them and from when a change counts. The table of `heel settings`, the chat and `settings.sh` go by that,
so they need no change. A new one also gets a flag of `heel`, and `heel help`, [Settings](settings.md) and the heel-settings
skill name it.

Only the program reads and writes settings (`dashboard/src/settings/`). Scripts, the skills and the coordinator call
`skills/heel-settings/settings.sh`, which just starts it: after a change, run `dashboard/build.sh` first. Never read a file of
settings in a script, and never go on without a value when `settings.sh` fails: what the user has set, such as `Permissions`,
would then count as not set. Its checks are Rust tests in `dashboard/src/settings/tests/`, which take two seconds together
(`cargo test --manifest-path dashboard/Cargo.toml`), and in `dashboard/tests/program/settings.rs`, for what its process has to do with.

A script that sets a project up can show the table first, as `heel init` does: `heel settings --start`, in the project's folder
and in any terminal. It exits with 0 if the user went on with enter, and with 1 or 2 if it couldn't be shown. With any other
status nothing is to start: 3 after `q` or Ctrl-C, or that of a signal before it was shown. It writes only what the user
changes.

## Making a release

A version is a tag like `v0.2.0` on a commit of `main`, higher than the last release. First a pull request puts the same version
in [`herdr-plugin.toml`](../herdr-plugin.toml): it's what herdr shows. Then, in a terminal, in the clone:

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

**What the version is about in short** can come first: write it in `release/v0.2.0.md`, on `main` before the tag. The release then
begins with that, and the list of titles is below, folded up.

## The pictures in the README

All of them show a made-up project.

- `docs/record.py` makes `docs/demo.gif`. Its first lines say how.
- `docs/diagram.py` writes the diagram, `docs/pictures/how-light.svg` and `how-dark.svg`.
- `docs/pictures/layout.png`, `window.png` and `report.png` are drawn from a screen of the real herdr and the real report, with stand-ins for
  Claude Code and `gh`. There is no script for them here: take new ones when the panes look different.
