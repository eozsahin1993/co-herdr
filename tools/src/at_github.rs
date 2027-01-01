//! All checks of a commit at GitHub, before it's pushed to its own branch: on a branch try/<commit>-<time>, which is gone
//! afterwards. So nothing red gets to a topic's branch, and what fails only on Linux is seen before.
//!
//!     tests/try.sh [<commit> [<remote>]]    HEAD, and origin. It fails unless all of it is green. before_push.rs runs it after the
//!                                           quick checks, before a push of Claude's
//!
//! That branch starts the same workflows as a push of the commit's own, and each sees for itself whether anything of its own has
//! changed. But there a failed job doesn't fail its run (continue-on-error), as GitHub writes the user a mail for each run that
//! failed. So what counts here is how each job went, and not only the run.

use crate::run::{
    asked, command, commit_of, ends_by_itself, forgets_the_hook, git, is_there, quietly, says_why, short, waits, Done, Stop,
};
use crate::tried::commit_of_a_try;
use std::env;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

const BY_EVERY_PUSH: &str = "\n  push:\n    branches: ['**']";
const IS_QUIET: &str = "continue-on-error: ${{ startsWith(github.ref, 'refs/heads/try/') }}";

/// Nothing is pushed, and why.
fn refuses<T>(why: impl AsRef<str>) -> Done<T> {
    println!("FAIL  try: {}\nA person can push it all the same, in a terminal of their own: git push", why.as_ref());
    Err(Stop::said())
}

pub fn run(words: &[&str]) -> Done {
    forgets_the_hook()?;
    ends_by_itself();
    let name = words.first().unwrap_or(&"HEAD");
    let remote = words.get(1).unwrap_or(&"origin");
    let commit = commit_of(name).ok_or_else(|| Stop::new(format!("there is no commit {name} here"), 1))?;
    let short_name = short(&commit);

    let workflows = workflows_of(&commit)?;
    if workflows.is_empty() {
        return Ok(()); // a branch of pictures
    }
    let Some(said) = asked(&mut git(&["ls-remote", remote, "refs/heads/main"])) else {
        return refuses(format!("{remote} can't be reached, so nothing was checked at GitHub"));
    };
    let Some(main) = said.split('\t').next().filter(|main| !main.is_empty()) else {
        println!("note  {short_name} wasn't tried at GitHub: {remote} has no main to check it with");
        return Ok(());
    };
    let passed =
        asked(&mut git(&["rev-parse", "--path-format=absolute", "--git-path", "passed-at-github"])).ok_or_else(Stop::said)?;
    let passed = Path::new(&passed);
    let this = format!("{commit} {main}");
    if fs::read_to_string(passed).unwrap_or_default().lines().any(|line| line == this) {
        println!("{short_name} has passed all checks at GitHub already");
        return Ok(());
    }

    if !is_there("gh") {
        return refuses("this needs gh, to see how the checks went at GitHub: https://cli.github.com");
    }
    let url = quietly(&mut git(&["remote", "get-url", "--push", remote])).unwrap_or_else(|| (*remote).to_owned());
    let about = ["repo", "view", &url, "--json", "nameWithOwner,isFork", "--jq", r#""\(.nameWithOwner) \(.isFork)""#];
    let Some(about) = asked(&mut command("gh", about)) else {
        return refuses(format!("gh can't read {url}, as said above"));
    };
    let (repo, is_fork) = about.split_once(' ').unwrap_or((&about, ""));
    if is_fork == "true" {
        println!("note  {short_name} wasn't tried at GitHub: {repo} is a fork, and its pull request runs the checks");
        return Ok(());
    }

    // Its own commit there, so that nothing of a try is shown for the real one.
    let tried = commit_of_a_try(&commit).ok_or_else(Stop::said)?;
    let began;
    let runs = {
        let branch = Branch::pushed(remote, &tried, short_name)?;
        began = Instant::now();
        let at_github = Runs { repo, branch: &branch.name, commit: &tried };
        let runs = at_github.when_done(&workflows, began)?;
        // "<tree> <check>" for each that failed in a try of those files: if it passes later without a change, it fails by chance.
        let files = asked(&mut git(&["rev-parse", &format!("{commit}^{{tree}}")])).ok_or_else(Stop::said)?;
        let by_chance = passed.with_file_name("failed-at-github");
        let is_red = tells_what_failed(repo, &runs, main, |name| adds(&by_chance, &format!("{files} {name}")))?;
        if is_red {
            println!("If that has nothing to do with the change, push once more: what passes then is named as one that fails by chance");
            return Err(Stop::said());
        }
        adds(passed, &this)?;
        let before = fs::read_to_string(&by_chance).unwrap_or_default();
        let mut names: Vec<&str> = before.lines().filter_map(|line| line.strip_prefix(&files)?.strip_prefix(' ')).collect();
        names.sort_unstable();
        names.dedup();
        if !names.is_empty() {
            println!("note  failed in a try of these same files before, and passed now. Unless main has changed that, it fails by chance: fix it, or name it in your report");
            names.iter().for_each(|name| println!("        {name}"));
        }
        runs
    };
    let minutes = (began.elapsed().as_secs() + 30) / 60;
    println!("{short_name} passed all checks at GitHub, with main at {} merged in, in {minutes} minutes:", short(main));
    runs.iter().for_each(|run| println!("  {}", run.link));
    Ok(())
}

fn adds(file: &Path, line: &str) -> Done {
    Ok(writeln!(File::options().append(true).create(true).open(file)?, "{line}")?)
}

/// The workflows that a push of any branch starts, by their files in that commit.
fn workflows_of(commit: &str) -> Done<Vec<String>> {
    let files = asked(&mut git(&["ls-tree", "--name-only", commit, ".github/workflows/"])).ok_or_else(Stop::said)?;
    let mut found = Vec::new();
    for file in files.lines().filter(|file| file.ends_with(".yml")) {
        let text = asked(&mut git(&["show", &format!("{commit}:{file}")])).ok_or_else(Stop::said)?;
        if !text.contains(BY_EVERY_PUSH) {
            continue;
        }
        if !text.contains(IS_QUIET) {
            return refuses(format!(
                "{file} is from before there were tries, so each failure would be a mail to the user. Merge main into the branch first"
            ));
        }
        found.push(file.to_owned());
    }
    Ok(found)
}

/// The branch of this try, as long as this is there.
struct Branch<'a> {
    remote: &'a str,
    name: String,
}

impl<'a> Branch<'a> {
    fn pushed(remote: &'a str, tried: &str, of: &str) -> Done<Self> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
        // Those that a killed one has left. No try takes an hour.
        let is_old = |name: &&str| parts_of(name).and_then(|(_, at)| at.parse::<u64>().ok()).is_some_and(|at| now > at + 3600);
        let there = quietly(&mut git(&["ls-remote", remote, "refs/heads/try/*"])).unwrap_or_default();
        let old = there.lines().filter_map(|line| line.split('\t').nth(1)).filter(is_old);
        let old: Vec<&str> = old.collect();
        if !old.is_empty() {
            quietly(git(&["push", "--quiet", remote, "--delete"]).args(old));
        }
        let name = format!("try/{of}-{now}");
        println!("{of} goes to GitHub as {name} first, where all checks run. That takes about 4 minutes: run git push in the background, or give it 10");
        let branch = Branch { remote, name };
        // GitHub's offer to open a pull request for it is for nobody.
        let to = format!("{tried}:refs/heads/{}", branch.name);
        if let Err(why) = says_why(&mut git(&["push", "--quiet", remote, &to])) {
            waits(Duration::ZERO)?;
            return refuses(format!("{} couldn't be pushed: {why}", branch.name));
        }
        Ok(branch)
    }
}

impl Drop for Branch<'_> {
    /// Its runs go on without the branch. To end them could be one more mail.
    fn drop(&mut self) {
        if quietly(&mut git(&["push", "--quiet", self.remote, "--delete", &self.name])).is_none() {
            println!("note  {} couldn't be deleted: a later try does that", self.name);
        }
    }
}

/// The commit and the time that the branch of a try is named after, if it's one's.
fn parts_of(branch: &str) -> Option<(&str, &str)> {
    let (commit, at) = branch.strip_prefix("refs/heads/try/")?.split_once('-')?;
    let is_a_commit = commit.len() == 7 && commit.bytes().all(|one| matches!(one, b'0'..=b'9' | b'a'..=b'f'));
    (is_a_commit && at.len() == 10 && at.bytes().all(|one| one.is_ascii_digit())).then_some((commit, at))
}

/// The commit that this branch is a try of, by its first characters.
pub fn commit_in(branch: &str) -> Option<&str> {
    parts_of(branch).map(|(commit, _)| commit)
}

/// What GitHub runs for it.
struct Runs<'a> {
    repo: &'a str,
    branch: &'a str,
    commit: &'a str,
}

struct Run {
    id: String,
    status: String,
    link: String,
    file: String,
    ended: String,
}

impl Runs<'_> {
    fn now(&self) -> Result<Vec<Run>, String> {
        let Runs { repo, branch, commit } = self;
        let of = format!("repos/{repo}/actions/runs?event=push&branch={branch}&head_sha={commit}&per_page=100");
        let those = ".workflow_runs[] | [.id, .status, .html_url, .path, .conclusion] | @tsv";
        let said = says_why(&mut command("gh", ["api", &of, "--jq", those]))?;
        let run = |line: &str| {
            let mut parts = line.split('\t').map(str::to_owned);
            let mut next = || parts.next().unwrap_or_default();
            Run { id: next(), status: next(), link: next(), file: next(), ended: next() }
        };
        Ok(said.lines().map(run).collect())
    }

    /// All of them, once each workflow has one and has done with it.
    fn when_done(&self, workflows: &[String], began: Instant) -> Done<Vec<Run>> {
        let every = Duration::try_from_secs_f64(number("HEEL_TRY_EVERY", 10.0)).unwrap_or_default();
        let (start, limit) = (number("HEEL_TRY_START", 180.0) as u64, number("HEEL_TRY_MINUTES", 30.0) as u64);
        let (mut links, mut failed) = (String::new(), 0);
        loop {
            waits(every)?;
            let seconds = began.elapsed().as_secs();
            match self.now() {
                Ok(runs) => {
                    failed = 0;
                    let is_missing = |file: &&String| !runs.iter().any(|run| run.file == **file);
                    let missing: Vec<&str> = workflows.iter().filter(is_missing).map(String::as_str).collect();
                    if missing.is_empty() && runs.iter().all(|run| run.status == "completed") {
                        return Ok(runs);
                    }
                    if !missing.is_empty() && seconds >= start {
                        return refuses(format!(
                            "GitHub hasn't started {} for {}. It starts nothing for a commit with [skip ci] in its message",
                            missing.join(","),
                            self.branch
                        ));
                    }
                    links = runs.iter().map(|run| run.link.as_str()).collect::<Vec<_>>().join(" ");
                }
                Err(why) => {
                    failed += 1;
                    if failed == 6 {
                        return refuses(format!(
                            "GitHub doesn't say how the checks went: {}",
                            why.lines().next().unwrap_or_default()
                        ));
                    }
                }
            }
            if seconds / 60 >= limit {
                return refuses(format!("the checks at GitHub aren't done after {} minutes: {links}", seconds / 60));
            }
        }
    }
}

fn number(name: &str, usual: f64) -> f64 {
    env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(usual)
}

/// Whether anything did. Each check that failed goes to `notes`.
fn tells_what_failed(repo: &str, runs: &[Run], main: &str, mut notes: impl FnMut(&str) -> Done) -> Done<bool> {
    let mut is_red = false;
    for run in runs {
        let workflow = Path::new(&run.file).file_stem().unwrap_or_default().to_string_lossy();
        let jobs = format!("repos/{repo}/actions/runs/{}/jobs?per_page=100", run.id);
        let Some(jobs) = asked(&mut command("gh", ["api", &jobs, "--jq", ".jobs[] | [.conclusion, .name] | @tsv"])) else {
            return refuses(format!("GitHub doesn't say how {workflow} went: {}", run.link));
        };
        let Some(bad) = what_is_bad(&jobs, &run.ended) else { continue };
        is_red = true;
        println!("FAIL  {workflow} at GitHub, with main at {} merged in: {bad}\n{}", short(main), run.link);
        let mut log = command("gh", ["run", "view", &run.id, "-R", repo, "--log-failed"]);
        let log =
            log.stdin(std::process::Stdio::null()).output().map(|out| [out.stdout, out.stderr].concat()).unwrap_or_default();
        let said = of_the_log(&String::from_utf8_lossy(&log));
        said.iter().for_each(|line| println!("{line}"));
        let mut names: Vec<&str> = said.iter().filter_map(|line| line.strip_prefix("  FAIL  ")).collect();
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            notes(&format!("{workflow}: {bad}"))?;
        }
        names.into_iter().try_for_each(&mut notes)?;
        io::stdout().flush()?;
    }
    Ok(is_red)
}

/// What there is against a run, by "<how it ended>\t<name>" of each of its jobs, and how it ended itself.
fn what_is_bad(jobs: &str, ended: &str) -> Option<String> {
    let jobs: Vec<(&str, &str)> = jobs.lines().filter_map(|job| job.split_once('\t')).collect();
    let bad: Vec<String> = jobs
        .iter()
        .filter(|(ended, _)| !matches!(*ended, "success" | "skipped" | "neutral"))
        .map(|(ended, name)| format!("{ended} {name}"))
        .collect();
    if !bad.is_empty() {
        return Some(bad.join(", "));
    }
    if !jobs.iter().any(|(ended, _)| *ended == "success") {
        return Some("none of its jobs ran".to_owned());
    }
    // As one that was cancelled before its last job began.
    (ended != "success").then(|| format!("the run is {}", if ended.is_empty() { "without a result" } else { ended }))
}

/// What the failed jobs of a run said, without the checks that passed and the commands of the steps. Of each at most 100 lines, and
/// the beginning of a long one: all that a terminal has shown can be in one.
fn of_the_log(log: &str) -> Vec<String> {
    let (mut all, mut lines, mut last) = (Vec::new(), Vec::<String>::new(), "");
    // How many of the last lines were said by the check that isn't named yet, and whether it's the command of a step.
    let (mut held, mut is_quiet) = (0, false);
    let ends = |lines: &mut Vec<String>, all: &mut Vec<String>| {
        let from = lines.len().saturating_sub(100);
        all.extend(lines.drain(..).skip(from).map(|line| format!("  {}", line.chars().take(300).collect::<String>())));
    };
    let log = plain(log);
    for line in log.lines() {
        // "<job>\t<step>\t<time> <what it said>"
        let mut parts = line.splitn(3, '\t');
        let (job, line) = match (parts.next(), parts.next(), parts.next()) {
            (Some(job), Some(_), Some(said)) => (job, without_its_time(said)),
            _ => ("", line),
        };
        if job != last {
            ends(&mut lines, &mut all);
            (held, is_quiet) = (0, false);
            if !job.is_empty() {
                all.push(format!("{job}:"));
            }
            last = job;
        }
        is_quiet |= line.starts_with("##[group]");
        if line.starts_with("##[endgroup]") {
            is_quiet = false;
        } else if is_quiet {
        } else if line.starts_with("ok ") {
            lines.truncate(lines.len() - held); // with what it had said itself
            held = 0;
        } else {
            lines.push(line.to_owned());
            held = if line.starts_with("      ") { held + 1 } else { 0 };
        }
    }
    ends(&mut lines, &mut all);
    all
}

fn without_its_time(said: &str) -> &str {
    said.split_once(' ').filter(|(time, _)| time.ends_with('Z')).map_or(said, |(_, rest)| rest)
}

/// Without colors, and without anything else that does something in a terminal.
fn plain(text: &str) -> String {
    let (mut plain, mut rest) = (String::with_capacity(text.len()), text);
    while let Some((before, after)) = rest.split_once("\x1b[") {
        plain.push_str(before);
        let end = after.trim_start_matches(|one: char| one.is_ascii_digit() || one == ';' || one == '?');
        rest = end.strip_prefix(|one: char| one.is_ascii_alphabetic()).unwrap_or(after);
    }
    plain.push_str(rest);
    plain.retain(|one| !one.is_ascii_control() || one == '\t' || one == '\n');
    plain
}
