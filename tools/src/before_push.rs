//! The quick checks of a commit before it's pushed, in about a minute: the Rust lints and tests if it changed, the checks that
//! read the whole repo, and those of what changed, the nearest first (checks/touched.rs). ShellCheck, and what there is no time for,
//! aren't left out: the push goes out only after all checks have passed at GitHub too (at_github.rs). Only one straight to main has no
//! try, and gets them afterwards, in main's own CI.
//!
//!     tests/before-push.sh [<commit> [<since>]]    HEAD, and what changed since the last push of this branch
//!     tests/before-push.sh --install               have git run it before each push of Claude's in this repo, in all its worktrees.
//!                                                  .claude/settings.json does that when a session of Claude's begins
//!     tests/before-push.sh --hook [<remote>]       what git then runs, with a line for each branch or tag on stdin
//!
//! It checks the commit itself, in a clone that is gone afterwards: nothing that isn't committed counts. And with main merged in,
//! as CI does it (as_merged.rs). Whatever isn't done in time is left to GitHub, and said.

mod hook;
mod place;
#[cfg(test)]
mod tests;

use crate::as_merged::{clashes, merges};
use crate::run::{
    as_called, asked, command, commit_of, ends_by_itself, forgets_the_hook, git, goes, quietly, short, waits, Done, Stop,
};
use place::Place;
use std::env;
use std::fs::{self, File};
use std::io::Write as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

pub fn run(words: &[&str]) -> Done {
    match words {
        ["--install"] => hook::installs(),
        ["--hook", more @ ..] => hook::run(more.first().copied()),
        [] => checks("HEAD", None),
        [commit] => checks(commit, None),
        [commit, since, ..] => checks(commit, Some(since)),
    }
}

/// The main of the remote that is pushed to, or else of one that has one.
fn main_of_a_remote() -> Option<String> {
    let remotes = asked(&mut git(&["remote"])).unwrap_or_default();
    let pushed_to = env::var("HEEL_REMOTE").unwrap_or_default();
    let has_main = |remote: &&str| !remote.is_empty() && commit_of(&format!("refs/remotes/{remote}/main")).is_some();
    let remote = [pushed_to.as_str(), "origin"].into_iter().chain(remotes.lines()).find(has_main)?;
    if quietly(&mut git(&["fetch", "--quiet", remote, "main"])).is_none() {
        println!("note  main couldn't be fetched: it's checked with the one that was fetched last");
    }
    commit_of(&format!("refs/remotes/{remote}/main"))
}

fn checks(name: &str, since: Option<&str>) -> Done {
    ends_by_itself();
    forgets_the_hook()?;
    let (here, began) = (env::current_dir()?, Instant::now());
    let commit = commit_of(name).ok_or_else(|| Stop::new(format!("there is no commit {name} here"), 1))?;
    let short_name = short(&commit);
    let Some(main) = main_of_a_remote() else {
        println!("note  {short_name} wasn't checked: no remote here has a main to check it with");
        return Ok(());
    };
    let Some(base) = quietly(&mut git(&["merge-base", &main, &commit])) else {
        println!("note  {short_name} wasn't checked: it has nothing in common with main, like a branch of pictures");
        return Ok(());
    };
    names_no_home_folder(&main, &commit)?;
    let since = since.map(str::to_owned).or_else(|| quietly(&mut git(&["rev-parse", "--verify", "--quiet", "@{push}"])));
    // A new branch, or one that was set back: then it's all that the branch has.
    let is_before = |since: &String| quietly(&mut git(&["merge-base", "--is-ancestor", since, &commit])).is_some();
    let since = since.filter(is_before).unwrap_or(base);

    // One that has passed needn't again. This file is the worktree's own.
    let passed =
        asked(&mut git(&["rev-parse", "--path-format=absolute", "--git-path", "passed-before-push"])).ok_or_else(Stop::said)?;
    let passed = Path::new(&passed);
    let this = format!("{commit} {main}");
    let has_this = |file: &Path| fs::read_to_string(file).unwrap_or_default().lines().any(|line| line == this);
    if has_this(passed) || has_this(&passed.with_file_name("passed-at-github")) {
        println!("{short_name} has passed its quick checks already");
        return Ok(());
    }

    let place = Place::new()?;
    makes_the_clone(&here, &place, &commit, &main)?;
    let limit = env::var("HEEL_LIMIT").ok().and_then(|limit| limit.parse().ok()).unwrap_or(55);
    let mut said = tests(&place, limit, &["--touched", &since, &main])?;
    let (late, ran) = (said.not_finished(), said.how_many_ran());
    let mut second_try = None;
    // On a busy machine one may only have been too slow. So a few that failed get a second try, by themselves.
    let failed = if said.is_ok { Vec::new() } else { said.failed() };
    if (1..=3).contains(&failed.len()) && !failed.iter().any(|name| name.starts_with("cargo_")) {
        let again = tests(&place, limit.min(30), &failed.iter().map(String::as_str).collect::<Vec<_>>())?;
        let late = again.not_finished();
        if again.is_ok && late.is_empty() {
            said.is_ok = true;
            second_try = Some(failed.join(" "));
        } else if again.is_ok {
            // It did fail once, and nothing says that it can pass.
            said.text += &format!("note  the second try had no time for {late}\n");
        }
    }
    if !said.is_ok {
        said.text.lines().filter(|line| !line.starts_with("ok ")).for_each(|line| println!("{line}"));
        return Err(Stop::said());
    }
    if late.is_empty() {
        fs::write(passed, this + "\n")?;
    }
    println!(
        "{short_name} passed its quick checks, with main at {}, in {} s: {} checks that go with the change, the nearest first",
        short(&main),
        began.elapsed().as_secs(),
        ran.as_deref().unwrap_or("none of the")
    );
    if !late.is_empty() {
        println!("note  not finished in the time, and left to GitHub: {late}");
    }
    if let Some(names) = second_try {
        println!("note  passed only at the second try: {names}");
    }
    Ok(())
}

/// Once it's pushed, a message is public for good, and git writes a folder into that of a merge by itself: "Merge branch 'x' of /..."
fn names_no_home_folder(main: &str, commit: &str) -> Done {
    let home = env::var("HOME").unwrap_or_default();
    if home.is_empty() || home == "/" {
        return Ok(());
    }
    let of = format!("{main}..{commit}");
    let names =
        asked(&mut git(&["log", "--format=      %h %s", "--fixed-strings", "--grep", &home, &of])).ok_or_else(Stop::said)?;
    if names.is_empty() {
        return Ok(());
    }
    println!("FAIL  these messages name your home folder. Write them anew, as with a rebase, and merge a branch by its name (origin/<branch>):\n{names}");
    Err(Stop::said())
}

/// The commit with main merged in, in repo/ of that place, where all goes on from here.
fn makes_the_clone(here: &Path, place: &Place, commit: &str, main: &str) -> Done {
    let repo = place.path().join("repo");
    let is_made = goes(git(&["clone", "--quiet", "--shared", "--no-checkout"]).arg(here).arg(&repo));
    if !is_made || env::set_current_dir(&repo).is_err() || !goes(&mut git(&["checkout", "--quiet", "--detach", commit])) {
        return Err(Stop::new("FAIL  before-push: it can't be cloned, as said above, so nothing was checked", 1));
    }
    waits(Duration::ZERO)?;
    if !merges(main) {
        let files = clashes();
        let files = if files.is_empty() { files } else { format!(", because of {files}") };
        println!("FAIL  main ({}) can't be merged into {}{files}. Merge main into the branch first", short(main), short(commit));
        return Err(Stop::said());
    }
    // What cargo built for the last of these is used again, in a folder apart from the worktree's own: cargo goes by the time of the
    // files, and would take one's program for the other's. So is the worktree's program, if it's that of these sources.
    let mut exclude = File::options().append(true).create(true).open(".git/info/exclude")?;
    for of in ["dashboard", "tools"] {
        writeln!(exclude, "/{of}/target")?;
        let built = here.join(of).join("target/before-push");
        fs::create_dir_all(&built)?;
        fs::create_dir_all(of)?;
        std::os::unix::fs::symlink(built, Path::new(of).join("target"))?;
    }
    fs::create_dir_all("dashboard/bin")?;
    let program = asked(&mut command("bash", ["-c", r#"source dashboard/binary.sh; echo "$program""#])).ok_or_else(Stop::said)?;
    let of_the_worktree = here.join("dashboard/bin").join(Path::new(&program).file_name().unwrap_or_default());
    if !(of_the_worktree.is_file() && fs::copy(of_the_worktree, &program).is_ok()) {
        quietly(&mut command("dashboard/fetch.sh", [""; 0])); // without it, tests/run.sh builds one
    }
    waits(Duration::ZERO)
}

/// What a run of the tests said.
struct Said {
    text: String,
    is_ok: bool,
}

impl Said {
    /// What it had no time for, in a line.
    fn not_finished(&self) -> String {
        self.text.lines().filter_map(|line| line.strip_prefix("not finished: ")).collect::<Vec<_>>().join(", ")
    }

    /// Of the checks that go with the change, as "<n> of the <n>".
    fn how_many_ran(&self) -> Option<String> {
        let line = self.text.lines().find_map(|line| line.strip_suffix(" checks that go with this change ran"))?;
        line.contains(" of the ").then(|| line.to_owned())
    }

    /// The checks that failed, as tests/run.sh takes them.
    fn failed(&self) -> Vec<String> {
        let is_title = |line: &&str| line.strip_suffix(" failed:").is_some_and(|n| n.bytes().all(|one| one.is_ascii_digit()));
        let names = self.text.lines().skip_while(|line| !is_title(line)).skip(1);
        names.map(|line| line.strip_prefix("  ").unwrap_or(line).replacen(": ", ":", 1).replace(' ', "_")).collect()
    }
}

/// tests/run.sh with those words, for so many seconds. In a process group of its own, to end what still runs then. What a test that is
/// ended leaves behind is in that place, and goes with it.
fn tests(place: &Place, limit: u64, words: &[&str]) -> Done<Said> {
    let last = Instant::now() + Duration::from_secs(limit + limit / 4 + 5);
    let file = place.path().join("said");
    let said = File::create(&file)?;
    let mut run = command("nice", ["-n", "10", "tests/run.sh"].iter().chain(words));
    as_called(&mut run).env("HEEL_LIMIT", limit.to_string()).env("TMPDIR", place.path());
    let mut run = run.stdin(Stdio::null()).stdout(said.try_clone()?).stderr(said).process_group(0).spawn()?;
    place.runs(run.id());
    let status = loop {
        if let Some(status) = run.try_wait()? {
            break Some(status);
        }
        if Instant::now() > last {
            break None;
        }
        waits(Duration::from_millis(200))?;
    };
    let mut text = String::from_utf8_lossy(&fs::read(&file)?).into_owned();
    if status.is_none() {
        // It should have stopped by itself. What it had said by then still holds.
        text += "not finished: tests/run.sh itself\n";
    }
    place.ends_all();
    let _ = run.wait();
    let is_ok = status.map_or_else(|| !text.lines().any(|line| line.starts_with("FAIL  ")), |status| status.success());
    Ok(Said { text, is_ok })
}
