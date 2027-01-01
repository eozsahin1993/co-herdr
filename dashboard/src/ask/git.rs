//! git: the repository, its worktrees and branches, and what the skills keep with a branch in its settings.

use super::{harmless, Failed, Group, Result, Why, DAY};
use crate::shared::topic::Branch;
use crate::system::is_nothing;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What git prints for that.
pub fn run(args: &[&str]) -> Result<String> {
    super::run("git", args)
}

/// Clones that repository's main into that empty folder. What git prints goes into `log`.
pub fn clones_main(log: &Path, from: &str, to: &str) -> Result<()> {
    let how = ["clone", "--quiet", "--origin", "origin", "--single-branch", "--branch", "main", from, to];
    super::printed_to(log, to, "git", &how)
}

/// The git folder that all worktrees of the repository here share, as it is.
pub fn common() -> Result<Vec<u8>> {
    let mut path = super::output("git", &["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    path.truncate(path.trim_ascii_end().len());
    Ok(path)
}

/// The repository's worktrees, as git lists them: the first one is the main checkout.
pub fn worktrees() -> Result<String> {
    run(&["worktree", "list", "--porcelain"])
}

/// The names of its branches here, a line each.
pub fn branches() -> Result<String> {
    run(&["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"])
}

/// Whether there is a branch of that name. A list of them can have it in other letters where files are found in both, as on a Mac.
pub fn has(branch: &str) -> bool {
    run(&["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok()
}

/// The branch that the worktree in that folder is on, and the commit that it's at, each "" without one.
pub fn at(path: &str) -> (String, String) {
    let Ok(both) = run(&["-C", path, "rev-parse", "HEAD", "--symbolic-full-name", "HEAD"]) else {
        // It has no commit yet, or there is no worktree.
        return (run(&["-C", path, "branch", "--show-current"]).unwrap_or_default().trim_end().to_owned(), String::new());
    };
    let (head, name) = both.trim().split_once('\n').unwrap_or_default();
    let name = name.strip_prefix("refs/heads/").unwrap_or_default(); // none if it's detached
    (name.to_owned(), head.to_owned())
}

/// Gets all that its remote has by now, for as long as that takes.
pub fn fetch() -> Result<()> {
    super::run_to_its_end("git", &["fetch", "--quiet", "origin"]).map(drop)
}

/// The same, and forgets the branches that it doesn't have any more.
pub fn fetch_all() -> Result<()> {
    super::run_to_its_end("git", &["fetch", "--quiet", "--prune", "origin"]).map(drop)
}

/// Gets one branch of its remote. Nothing is said if that has none of the name.
pub fn fetch_one(branch: &str) {
    let what = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    let _ = super::run_to_its_end("git", &["fetch", "-q", "origin", &what]);
}

/// The branch of its remote that new ones begin at.
pub fn default_branch() -> String {
    known_default().unwrap_or("main".to_owned())
}

/// The same, if git knows it.
pub fn known_default() -> Option<String> {
    let head = run(&["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"]).ok()?;
    let head = head.trim_end_matches('\n');
    Some(head.strip_prefix("origin/").unwrap_or(head).to_owned()).filter(|branch| !branch.is_empty())
}

/// Whether a branch could be called that.
pub fn is_name(branch: &str) -> bool {
    run(&["check-ref-format", "--branch", branch]).is_ok()
}

/// What a branch changes, since it left that other commit: with `--stat` for a list of the files. It's as git prints it, in whatever
/// encoding the files are, and however long that takes.
pub fn changes(base: &str, commit: &str, how: &[&str]) -> Result<Vec<u8>> {
    let range = format!("{base}...{commit}");
    super::output_within(DAY, "git", &[&["diff"], how, &[&range]].concat())
}

/// The commits of a branch that the other one doesn't have, a line for each.
pub fn commits(base: &str, commit: &str) -> Result<Vec<u8>> {
    super::output_within(DAY, "git", &["log", "--oneline", "--no-decorate", &format!("{base}..{commit}")])
}

/// Another git can have the settings locked for a moment: so often it's tried again, and that far apart.
const TRIES: usize = 25;
const MOMENT: Duration = Duration::from_millis(200);

/// A repository, by its git folder or one of its worktrees, wherever this runs.
pub struct At<'a>(pub &'a str);

/// The one that this runs in.
pub const HERE: At = At(".");

impl At<'_> {
    pub fn run(&self, args: &[&str]) -> Result<String> {
        run(&[&["-C", self.0], args].concat())
    }

    /// What it prints there, however long that takes: for what goes through all files, or asks the remote.
    pub fn run_to_its_end(&self, args: &[&str]) -> Result<String> {
        super::run_to_its_end("git", &[&["-C", self.0], args].concat())
    }

    /// For what moves the files there, as from one version to another. Halfway, the rest would look like changes of the user's. Gives back
    /// what git said: with a file that it can't replace, it only says so and ends well.
    pub fn moves(&self, args: &[&str]) -> Result<String> {
        super::runs_whatever_comes("git", &[&["-C", self.0], args].concat())
    }

    /// Whether nothing is there any more, so that no git can ever answer for it. In doubt it isn't gone.
    pub fn is_gone(&self) -> bool {
        !self.0.is_empty() && matches!(std::fs::exists(self.0), Ok(false))
    }

    /// The commit that a name stands for, if there is one.
    pub fn commit(&self, name: &str) -> Option<String> {
        self.surely_commit(name).ok().flatten()
    }

    /// The same, where "there is none" may not be said of what nobody could look up: it fails then.
    pub fn surely_commit(&self, name: &str) -> Result<Option<String>> {
        let found = said_or_no(self.run(&["rev-parse", "--verify", "--quiet", name]))?;
        Ok(found.map(|commit| commit.trim_end().to_owned()))
    }

    /// Whether it has that commit. Fails if it can't be told.
    pub fn has_commit(&self, commit: &str) -> Result<bool> {
        match self.run(&["rev-parse", "--verify", "--quiet", &format!("{commit}^{{commit}}")]) {
            Err(failed) if !matches!(failed.why, Why::Ended(Some(_), _)) => Err(failed),
            found => Ok(found.is_ok()),
        }
    }

    /// Gets that one from its remote, which has more than its branches. If that has it no more, nothing is said.
    pub fn fetch_commit(&self, commit: &str) {
        let _ = self.run_to_its_end(&["fetch", "--quiet", "--no-write-fetch-head", "origin", commit]);
    }

    /// Whether the later commit has the earlier one in it, or is the same.
    pub fn is_in(&self, earlier: &str, later: &str) -> bool {
        self.is_surely_in(earlier, later).unwrap_or(false)
    }

    /// The same, and it fails if that can't be told.
    pub fn is_surely_in(&self, earlier: &str, later: &str) -> Result<bool> {
        Ok(said_or_no(self.run(&["merge-base", "--is-ancestor", earlier, later]))?.is_some())
    }

    /// Whether they have anything in common. Fails if it can't be told.
    pub fn are_related(&self, one: &str, other: &str) -> Result<bool> {
        Ok(said_or_no(self.run(&["merge-base", one, other]))?.is_some())
    }

    /// The commit that a worktree is at.
    pub fn head(&self) -> Result<String> {
        Ok(self.run(&["rev-parse", "HEAD"])?.trim_end().to_owned())
    }

    /// The commits that a branch here has had, the last one first, as far as git's log of it goes: also the one that it began at.
    pub fn was_at(&self, branch: &str) -> Result<Vec<String>> {
        let log = self.run(&["reflog", "show", "--format=%H", &format!("refs/heads/{branch}")])?;
        Ok(log.lines().map(str::to_owned).collect())
    }

    /// The commits that these names have had, as far as their logs go: of a name without one, none.
    pub fn were_at(&self, names: &[&str]) -> Result<Vec<String>> {
        let all = self.run(&[&WALK[..], &["--format=%H"], names, &["--"]].concat())?;
        let mut all: Vec<String> = all.lines().map(str::to_owned).collect();
        all.sort();
        all.dedup();
        Ok(all)
    }

    /// The commits that were made on a branch here, by the same log. A new branch has those of the default one as well.
    pub fn made_on(&self, branch: &str) -> Vec<String> {
        let log = self.run(&["reflog", "show", "--format=%H %gs", &format!("refs/heads/{branch}"), "--"]);
        log.unwrap_or_default().lines().filter_map(made_here).map(str::to_owned).collect()
    }

    /// When a branch here was made, or got its name, as far as that log goes.
    pub fn began(&self, branch: &str) -> Option<f64> {
        let log = self.run(&["reflog", "show", "--date=unix", "--format=%gd", &format!("refs/heads/{branch}"), "--"]).ok()?;
        log.lines().last()?.rsplit_once('{')?.1.split('}').next()?.parse().ok()
    }

    /// The branches here that have that commit.
    pub fn with_commit(&self, commit: &str) -> Vec<String> {
        let all = self.run(&["for-each-ref", "--contains", commit, "--format=%(refname:lstrip=2)", "refs/heads"]);
        all.unwrap_or_default().lines().map(str::to_owned).collect()
    }

    /// The commits of these that aren't in those, a line for each with what it's called.
    pub fn commits_beyond(&self, those: &[&str], these: &[&str]) -> Result<Vec<String>> {
        let log = self.run(&[&["log", "--oneline"], these, &["--not"], those, &["--"]].concat())?;
        Ok(log.lines().map(str::to_owned).collect())
    }

    /// Its worktrees, as git lists them: the first one is the main checkout.
    pub fn worktrees(&self) -> Result<String> {
        self.run(&["worktree", "list", "--porcelain"])
    }

    /// The git folder that all worktrees of the repository share.
    pub fn common(&self) -> Result<String> {
        let common = self.run(&["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
        Ok(common.trim_end_matches('\n').to_owned())
    }

    /// The same, and None outside a repository, or without git. It fails if git can't tell, as when it gives no answer, or when it
    /// doesn't read a repository because it's another user's.
    pub fn repo(&self) -> Result<Option<String>> {
        if !super::has("git") {
            return Ok(None);
        }
        self.parses(&["--path-format=absolute", "--git-common-dir"])
    }

    /// What `git rev-parse` says to that, and None outside a repository.
    fn parses(&self, what: &[&str]) -> Result<Option<String>> {
        // In English, as only its words say which of these it is.
        let args = [&["LC_ALL=C", "git", "-C", self.0, "rev-parse"], what].concat();
        match super::run("env", &args) {
            Ok(said) => Ok(Some(said.trim_end_matches('\n').to_owned())),
            // That of a worktree whose repository is gone goes on with the path to that.
            Err(failed) if failed.says("not a git repository (or any") => Ok(None),
            Err(failed) => Err(Failed::new("git rev-parse", failed.why)),
        }
    }

    /// Whether there is a branch of that name here.
    pub fn has(&self, branch: &str) -> bool {
        self.run(&["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok()
    }

    /// Where it gets from what others did. None if it was made here.
    pub fn origin(&self) -> Option<String> {
        let url = self.run(&["remote", "get-url", "origin"]).ok()?;
        Some(url.trim_end_matches('\n').to_owned())
    }

    /// The branch of its remote that new ones begin at. A repository made here, not cloned, doesn't know which one it is: then it's
    /// main, or the one that is checked out where there is no main.
    pub fn default_branch(&self) -> String {
        let of = |name: &str| {
            let branch = self.run(&["symbolic-ref", "--quiet", "--short", name]).ok()?;
            let branch = branch.trim_end_matches('\n');
            Some(branch.strip_prefix("origin/").unwrap_or(branch).to_owned()).filter(|branch| !branch.is_empty())
        };
        let known = of("refs/remotes/origin/HEAD").or_else(|| if self.has("main") { None } else { of("HEAD") });
        known.unwrap_or("main".to_owned())
    }

    /// Whether that is a worktree of its own, not the main checkout. False outside a repository.
    pub fn is_linked(&self) -> bool {
        let folders = self.run(&["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"]);
        folders.is_ok_and(|both| both.trim_end_matches('\n').split_once('\n').is_some_and(|(its, common)| its != common))
    }

    /// The branch that a worktree is on, and None on none.
    pub fn branch(&self) -> Result<Option<String>> {
        let name = self.run(&["branch", "--show-current"])?;
        Ok(Some(name.trim_end_matches('\n').to_owned()).filter(|name| !name.is_empty()))
    }

    /// What isn't committed there, a line for each file, and with `each` also for each one in a new folder. Whatever the user has set
    /// for `git status`: with their status.showUntrackedFiles, new files could be missing.
    pub fn uncommitted(&self, each: bool) -> Result<String> {
        let new = if each { "--untracked-files=all" } else { "--untracked-files=normal" };
        self.run_to_its_end(&["status", "--porcelain", new])
    }

    /// The files that aren't git's there, by their names from there: those that it ignores, with a / behind a folder that it ignores as a
    /// whole, or all the others.
    pub fn others(&self, ignored: bool) -> Result<Vec<PathBuf>> {
        let which: &[&str] = if ignored { &["--ignored", "--directory"] } else { &[] };
        let list = ["-C", self.0, "ls-files", "-z", "--others", "--exclude-standard"];
        let list = super::output_within(DAY, "git", &[&list, which].concat())?;
        let names = list.split(|byte| *byte == 0).filter(|name| !name.is_empty());
        Ok(names.map(|name| PathBuf::from(OsStr::from_bytes(name))).collect())
    }

    /// All that has changed in git's files there since the last commit.
    pub fn changes(&self) -> Result<Vec<u8>> {
        let args = ["-C", self.0, "diff", "--no-ext-diff", "--no-textconv", "--binary", "HEAD", "--"];
        super::output_within(DAY, "git", &args)
    }

    /// Whether that folder is a clone of its own, and not a plain copy that is in some other repository.
    pub fn is_clone(&self) -> bool {
        let top = self.run(&["rev-parse", "--show-toplevel"]).unwrap_or_default();
        crate::system::are_same(Path::new(top.trim_end_matches('\n')), Path::new(self.0))
    }

    /// The same, and it fails if git can't tell, as without its tools after an update of macOS.
    pub fn surely_is_clone(&self) -> Result<bool> {
        let top = self.parses(&["--show-toplevel"])?;
        Ok(top.is_some_and(|top| crate::system::are_same(Path::new(&top), Path::new(self.0))))
    }

    /// The names of all that is set in its own config.
    pub fn settings(&self) -> Result<String> {
        self.run(&["config", "--local", "--name-only", "--list"])
    }

    /// The branch that it's on, and None on none, as with a release. It's there also without a commit.
    pub fn on(&self) -> Option<String> {
        // Not --short, which says heads/main if there is a tag called main too.
        let name = self.run(&["symbolic-ref", "--quiet", "HEAD"]).unwrap_or_default();
        name.trim_end_matches('\n').strip_prefix("refs/heads/").map(str::to_owned)
    }

    /// Whether files of git's have changes there. Not whether there are new ones. Another git isn't held up meanwhile.
    pub fn has_changes(&self) -> Result<bool> {
        let args = ["--no-optional-locks", "-C", self.0, "status", "--porcelain", "--untracked-files=no"];
        super::run_to_its_end("git", &args).map(|changed| !changed.is_empty())
    }

    /// The tags of the commit that it's at, the highest version first.
    pub fn tags(&self) -> Result<Vec<String>> {
        let tags = self.run(&["tag", "--points-at", "HEAD", "--sort=-version:refname"])?;
        Ok(tags.lines().map(str::to_owned).collect())
    }

    /// The last tag like that before the commit that it's at.
    pub fn last_tag(&self, like: &str, not: &str) -> Option<String> {
        let tag = self.run(&["describe", "--tags", "--abbrev=0", "--match", like, "--exclude", not]).ok()?;
        Some(tag.trim_end().to_owned()).filter(|tag| !tag.is_empty())
    }

    /// The first characters of the commit that it's at, as many as it takes.
    pub fn short_head(&self) -> Result<String> {
        Ok(self.run(&["rev-parse", "--short", "HEAD"])?.trim_end().to_owned())
    }

    /// Gets that tag as its remote has it, whatever is here under the name.
    pub fn gets_tag(&self, tag: &str) -> Result<()> {
        let name = format!("refs/tags/{tag}");
        self.run_to_its_end(&["fetch", "--quiet", "--force", "origin", &format!("{name}:{name}")]).map(drop)
    }

    /// Goes to one that is here. Not over a file of the user's, also not one that git ignores.
    pub fn goes_to_tag(&self, tag: &str) -> Result<String> {
        let name = format!("refs/tags/{tag}");
        self.moves(&["-c", "advice.detachedHead=false", "checkout", "--quiet", "--no-overwrite-ignore", "--detach", &name])
    }

    /// What the remote has under that tag right now, and None if it has none.
    pub fn tag_at_remote(&self, tag: &str) -> Result<Option<String>> {
        let name = format!("refs/tags/{tag}");
        let there = self.run_to_its_end(&["ls-remote", "--tags", "origin", &name])?;
        let mut all = there.lines().filter_map(|line| line.split_once('\t'));
        Ok(all.find(|(_, its)| *its == name).map(|(commit, _)| commit.to_owned()))
    }

    /// How many commits the later one has that the earlier one hasn't.
    pub fn count(&self, earlier: &str, later: &str) -> usize {
        let count = self.run(&["rev-list", "--count", &format!("{earlier}..{later}")]);
        count.ok().and_then(|count| count.trim().parse().ok()).unwrap_or_default()
    }

    /// How many files have changes that aren't committed, or aren't known to git.
    pub fn changed(&self) -> Result<usize> {
        Ok(self.run(&["status", "--porcelain"])?.lines().count())
    }

    /// Whether there is a remote at all.
    pub fn has_remote(&self) -> bool {
        self.run(&["remote"]).is_ok_and(|remotes| !remotes.trim().is_empty())
    }

    /// What is kept with a branch under that name, such as coordReviewed.
    pub fn mark(&self, branch: &str, name: &str) -> Option<String> {
        self.surely_mark(branch, name).ok().flatten()
    }

    /// The same, and it fails if git can't say.
    pub fn surely_mark(&self, branch: &str, name: &str) -> Result<Option<String>> {
        let mark = said_or_no(self.run(&["config", "--get", &format!("branch.{branch}.{name}")]))?;
        Ok(mark.map(|mark| mark.trim_end_matches('\n').to_owned()).filter(|mark| !mark.is_empty()))
    }

    // --- Its remote ---

    /// All that the remote has right now, a commit and its name in each line. It asks for no password, and gives up on a network that is
    /// as good as gone.
    pub fn all_at_remote(&self) -> Result<String> {
        let slow = ["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=10"];
        let args = [&["GIT_TERMINAL_PROMPT=0", "git", "-C", self.0], &slow[..], &["ls-remote", "origin"]].concat();
        super::run_to_its_end("env", &args)
    }

    /// What kind each of these is, one in each line, of those that are here: a kind and a name in each.
    pub fn kinds_of(&self, these: &str) -> Result<String> {
        super::run_on(these, "git", &["-C", self.0, "cat-file", "--batch-check=%(objecttype) %(objectname)"])
    }

    /// The same for all that is in the repository, also what nothing leads to. Fails if git has anything to say,
    /// as it passes over what it can't read, such as a pack's damaged index, and ends as if all were well.
    pub fn all_objects(&self) -> Result<String> {
        let args = ["-C", self.0, "cat-file", "--batch-all-objects", "--batch-check=%(objecttype) %(objectname)"];
        let end = super::end_within(DAY, Group::Ours, None, "git", &args)?;
        if end.status == Some(0) && end.words.trim().is_empty() {
            return Ok(super::text(&end.out));
        }
        Err(Failed::new(super::named("git", &args), Why::Ended(end.status, end.words)))
    }

    /// Whether there is nothing in these commits that isn't in those.
    pub fn are_all_in(&self, these: &[&str], those: &[&str]) -> Result<bool> {
        let input: String =
            these.iter().map(|one| format!("{one}\n")).chain(those.iter().map(|one| format!("^{one}\n"))).collect();
        let more = super::run_on(&input, "git", &["-C", self.0, "rev-list", "--max-count=1", "--stdin"])?;
        Ok(more.trim().is_empty())
    }

    /// The commit that the remote has as that branch right now, and None if it has none.
    pub fn at_remote(&self, branch: &str) -> Result<Option<String>> {
        let name = format!("refs/heads/{branch}");
        let there = self.run_to_its_end(&["ls-remote", "--heads", "origin", &name])?;
        // It lists every one whose name ends like that.
        let mut all = there.lines().filter_map(|line| line.split_once('\t'));
        Ok(all.find(|(_, its)| *its == name).map(|(commit, _)| commit.to_owned()))
    }

    /// Deletes a branch here, whatever is in it: git doesn't know a squash merge.
    pub fn delete(&self, branch: &str) -> Result<()> {
        self.run(&["branch", "-D", branch]).map(drop)
    }

    /// Deletes a branch at the remote, but only if that is still at this commit. Without the hook that looks at each push.
    pub fn delete_at_remote(&self, branch: &str, commit: &str) -> Result<()> {
        let only = format!("--force-with-lease=refs/heads/{branch}:{commit}");
        self.run_to_its_end(&["push", "--quiet", "--no-verify", &only, "origin", &format!(":refs/heads/{branch}")]).map(drop)
    }

    /// Keeps that with it, or nothing any more.
    pub fn set_mark(&self, branch: &str, name: &str, value: Option<&str>) -> Result<()> {
        let name = format!("branch.{branch}.{name}");
        // A recent git waits a second for the lock itself: with that, all tries would take longer than Claude Code gives a hook.
        let set = |args: &[&str]| self.run(&[&["-c", "core.configLockTimeout=0", "config"], args].concat()).map(drop);
        match value {
            Some(value) => set(&["--replace-all", &name, value]),
            None => match set(&["--unset-all", &name]) {
                Err(failed) if matches!(failed.why, Why::Ended(Some(5), _)) => Ok(()), // it isn't there
                done => done,
            },
        }
    }

    /// The same, for what must not be lost.
    pub fn surely_set_mark(&self, branch: &str, name: &str, value: Option<&str>) -> Result<()> {
        for _ in 1..TRIES {
            if self.set_mark(branch, name, value).is_ok() {
                return Ok(());
            }
            super::pause(MOMENT);
        }
        self.set_mark(branch, name, value)
    }
}

/// The git folder of a repository that is asked only what would be lost with another folder: mostly one that somebody made there for a
/// while. Nothing is written to it, no hook of it starts, and it gets nothing from its remote: one with only a part of all commits would.
pub struct Stray<'a> {
    git: &'a str,
    /// Anybody can have written its settings, and git runs programs that those name.
    is_found: bool,
}

/// A remote of such a one.
#[derive(Debug, Default, PartialEq)]
pub struct Remote {
    pub name: String,
    /// Where it gets something from or puts something, each of them.
    pub addresses: Vec<String>,
    /// The names, as patterns, under which it keeps what that one had.
    pub kept: Vec<String>,
}

/// Something that isn't committed: as `git status` has it, and the name of the file in its worktree.
#[derive(Debug, PartialEq)]
pub struct Change {
    pub line: String,
    pub name: String,
    /// What was added of it, by git's name for that, if something else is in the file by now.
    pub added: Vec<String>,
}

/// A line of git's logs: what one of its names has led to.
pub struct Did {
    pub commit: String,
    /// In seconds.
    pub when: i64,
    /// As "commit: <its first line>".
    pub what: String,
}

impl Did {
    /// Whether that commit was made then.
    pub fn was_made(&self) -> bool {
        // What comes after that can be the first line of the commit: anything.
        let (did, how) = self.what.split_once(": ").unwrap_or((&self.what, ""));
        // Of a rebase each one on its way, but not where it starts or ends. A pull also says what it has fetched.
        let fetched = ["fast-forward", "forced-update", "storing ", "updating "];
        let is_old = ["(start)", "(finish)", "(abort)"].iter().any(|old| did.contains(old))
            || !did.ends_with(')') && fetched.iter().any(|one| how.to_ascii_lowercase().starts_with(one));
        let on_its_way = ["rebase", "pull"].iter().any(|one| did.starts_with(one)) && !is_old;
        on_its_way || is_made(&self.commit, &self.what) || how.starts_with("Merge made by")
    }

    /// Where it came from just as it is, in the words of whoever fetched it. None if they say more than is known here: the word after an
    /// option can be a part of that.
    pub fn from(&self) -> Option<&str> {
        const ALONE: [&str; 23] = [
            "-q",
            "--quiet",
            "-v",
            "--verbose",
            "-f",
            "--force",
            "-n",
            "--no-tags",
            "-t",
            "--tags",
            "-p",
            "--prune",
            "--ff-only",
            "--depth",
            "-u",
            "--update-head-ok",
            "-a",
            "--append",
            "-k",
            "--keep",
            "--atomic",
            "--progress",
            "--no-recurse-submodules",
        ];
        // Of a rebase it's the first line of a commit that was made then.
        let is_forward = |(did, how): (&str, &str)| how == "Fast-forward" && !did.ends_with(')');
        let pull = || self.what.strip_prefix("pull ").filter(|_| self.what.split_once(": ").is_some_and(is_forward));
        let words = self.what.strip_prefix("fetch ").or_else(pull)?;
        // As in "fetch -q --depth 1 origin pull/12/head:tried: storing head", and "fetch origin: fast-forward".
        let (words, _) = words.rsplit_once(": ")?;
        // Any other value can have a space in it.
        let is_whole = |word: &str| ["--depth=", "--filter="].iter().any(|option| word.starts_with(option));
        let mut words = words
            .split(' ')
            .skip_while(|word| ALONE.contains(word) || is_whole(word) || word.bytes().all(|c| c.is_ascii_digit()));
        words.next().filter(|word| !word.starts_with('-'))
    }
}

/// Goes through git's logs, whatever the user's settings say of `git log`.
const WALK: [&str; 5] = ["log", "--walk-reflogs", "--ignore-missing", "--no-show-signature", "--date=unix"];

impl<'a> Stray<'a> {
    /// The project's, or another one that stays: its settings are the user's.
    pub fn known(git: &'a str) -> Self {
        Stray { git, is_found: false }
    }

    /// One in a temporary folder. Nothing is asked of it if its settings have anything that isn't known to be harmless.
    pub fn found(git: &'a str) -> Self {
        Stray { git, is_found: true }
    }

    /// Looks at all files that git has its settings from, before each time it's asked.
    pub fn is_harmless(&self) -> Result<()> {
        let git = Path::new(self.git);
        let failed = |file: &Path, why: String| Failed::new(file.to_string_lossy(), Why::Broken(why));
        let read = |file: PathBuf| match fs::metadata(&file) {
            Err(error) if is_nothing(&error) => Ok(None),
            // Reading a pipe would never end.
            Ok(about) if !about.is_file() => Err(failed(&file, "it's no file".to_owned())),
            _ => fs::read(&file).map(Some).map_err(|error| failed(&file, error.to_string())),
        };
        // As git reads it: a blank at the end is part of the name.
        let end = |path: &[u8]| path.iter().rposition(|c| !b"\r\n".contains(c)).map_or(0, |last| last + 1);
        let of_all = |path: Vec<u8>| git.join(OsStr::from_bytes(&path[..end(&path)]));
        let common = read(git.join("commondir"))?.map(of_all).unwrap_or_else(|| git.to_owned());
        for file in [common.join("config"), git.join("config"), git.join("config.worktree")] {
            if let Some(odd) = read(file)?.and_then(|text| harmless::odd_one(&text)) {
                let why = format!("{} isn't known here, and git could run a program by it", crate::text::clean(&odd));
                return Err(Failed::new("its settings", Why::Broken(why)));
            }
        }
        Ok(())
    }

    /// With that to read. Without a worktree it's about no files: but where a repository says where its own are, and they are gone, as with
    /// one in a folder of another one, git would fail.
    fn ask(&self, input: Option<&str>, more: &[&str], args: &[&str]) -> Result<String> {
        // Where a git doesn't know the first one, it fails in place of a fetch: by the other one no way to fetch is allowed, whatever
        // its settings say.
        const NO_FETCH: [&str; 2] = ["GIT_NO_LAZY_FETCH=1", "GIT_ALLOW_PROTOCOL=none"];
        const QUIET: [&str; 5] = ["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null"];
        if self.is_found {
            self.is_harmless()?;
        }
        let more = if more.is_empty() { &["--work-tree", self.git] } else { more };
        let all = [&NO_FETCH[..], &["git", "--git-dir", self.git], more, &QUIET, args].concat();
        let end = super::end_within(DAY, Group::Ours, input, "env", &all)?;
        Ok(super::text(&super::passed("git", args, end)?))
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        self.ask(None, &[], args)
    }

    /// For each of these, whether it's there and of that kind, also if nothing leads to it any more.
    pub fn has(&self, these: &[&str], kind: &str) -> Result<Vec<bool>> {
        if these.is_empty() {
            return Ok(vec![]);
        }
        let input = these.join("\n") + "\n";
        let all = self.ask(Some(&input), &[], &["cat-file", "--batch-check=%(objecttype)"])?;
        let all: Vec<bool> = all.lines().map(|its| its == kind).collect();
        if all.len() == these.len() {
            Ok(all)
        } else {
            Err(Failed::new("git cat-file", Why::Odd))
        }
    }

    /// For each of these files, whether it has one with just that in it, under any name. Of a name with two lines nobody can ask.
    pub fn has_files(&self, files: &[&str]) -> Result<Vec<bool>> {
        if files.is_empty() {
            return Ok(vec![]);
        }
        let input = files.join("\n") + "\n";
        let all = self.ask(Some(&input), &[], &["hash-object", "--no-filters", "--stdin-paths"])?;
        let all: Vec<&str> = all.lines().collect();
        if all.len() == files.len() {
            self.has(&all, "blob")
        } else {
            Err(Failed::new("git hash-object", Why::Odd))
        }
    }

    /// The one that it was cloned from is the first one, unless it's gone.
    pub fn remotes(&self) -> Result<Vec<Remote>> {
        let all = self.run(&["config", "--local", "-z", "--get-regexp", r"^remote\..*\.(url|pushurl|fetch)$"]);
        let all = said_or_no(all)?.unwrap_or_default();
        let mut remotes: Vec<Remote> = vec![];
        for (key, value) in all.split('\0').filter_map(|one| one.split_once('\n')) {
            let Some((name, what)) = key.strip_prefix("remote.").and_then(|key| key.rsplit_once('.')) else { continue };
            let at = remotes.iter().position(|one| one.name == name).unwrap_or_else(|| {
                remotes.push(Remote { name: name.to_owned(), ..Remote::default() });
                remotes.len() - 1
            });
            match value.split_once(':') {
                _ if what != "fetch" => remotes[at].addresses.push(value.to_owned()),
                // Under any other name it can be its own too, also in a mirror: somebody can have pushed it there.
                Some((_, to)) if to.starts_with("refs/remotes/") => remotes[at].kept.push(pattern(to)),
                _ => {}
            }
        }
        Ok(remotes)
    }

    /// All commits that something in it leads to, each with its first line, but for those under these names, and those that are in one of
    /// these commits. And each stash, as one. Of a worktree of it only where that is at: what else only that one knows, it says itself.
    pub fn commits(&self, kept: &[&str], but: &[String]) -> Result<Vec<(String, String)>> {
        let stash = format!("--glob={}", pattern("refs/stash"));
        let kept: Vec<String> = kept.iter().map(|names| format!("--glob={names}")).collect();
        let but: String = but.iter().map(|commit| format!("^{commit}\n")).collect();
        let asks: [Vec<&str>; 3] = [
            // Only the last stash has a name, and the others are in its log, if it has one.
            vec!["--walk-reflogs", &stash],
            vec!["--no-walk", &stash],
            ["--stdin", "--exclude=refs/stash", "--all", "--not"].into_iter().chain(kept.iter().map(String::as_str)).collect(),
        ];
        let (mut all, mut seen) = (vec![], HashSet::new());
        for ask in asks {
            all.extend(self.list("%s", &ask, &but)?.into_iter().filter(|(commit, _)| seen.insert(commit.clone())));
        }
        Ok(all)
    }

    /// Each of those commits, and what was asked about it.
    fn list(&self, about: &str, which: &[&str], more: &str) -> Result<Vec<(String, String)>> {
        let all = self.ask(Some(more), &[], &[&["rev-list", &format!("--pretty=tformat:%H {about}")], which].concat())?;
        // "commit <name>", and below it the line that was asked for.
        let lines = all.lines().filter(|line| !line.starts_with("commit "));
        let both = lines.map(|line| line.split_once(' ').map(|(commit, its)| (commit.to_owned(), its.to_owned())));
        both.collect::<Option<_>>().ok_or_else(|| Failed::new("git rev-list", Why::Odd))
    }

    /// The commits that it began with, and when each was made: those without one before them, as far as it has them.
    pub fn first_commits(&self) -> Result<Vec<(String, i64)>> {
        let all = self.list("%ct", &["--max-parents=0", "--all"], "")?;
        Ok(all.into_iter().map(|(commit, when)| (commit, when.parse().unwrap_or_default())).collect())
    }

    /// The commits with a tag that came with a clone made in that second: not one that was set later, which has a file of its own.
    pub fn tagged_before(&self, when: i64) -> Result<Vec<String>> {
        let all = self.run(&["for-each-ref", "--format=%(objectname) %(refname)", "refs/tags"])?;
        let all = all.lines().filter_map(|line| line.split_once(' ')).filter(|(_, tag)| !Path::new(self.git).join(tag).exists());
        let all: String = all.map(|(its, _)| format!("{its}\n")).collect();
        if all.is_empty() {
            return Ok(vec![]);
        }
        let all = self.list("", &["--no-walk", "--stdin", &format!("--until={}", when - 1)], &all)?;
        Ok(all.into_iter().map(|(commit, _)| commit).collect())
    }

    /// All commits that something in it leads to, also only a log, and those that these lead to, as far as it still has them.
    pub fn all_commits(&self, and: &[String]) -> Result<HashSet<String>> {
        let ask = ["rev-list", "--ignore-missing", "--stdin", "--all", "--reflog"];
        Ok(self.ask(Some(&(and.join("\n") + "\n")), &[], &ask)?.lines().map(str::to_owned).collect())
    }

    /// What its logs say, also those of its worktrees: the newest one of each name first. Without commits that it has no more.
    pub fn log(&self) -> Result<Vec<Did>> {
        let all = self.run(&[&WALK[..], &["--format=%H %gd %gs", "--all"]].concat())?;
        // As in "<commit> HEAD@{1767225600} commit: tried".
        let one = |line: &str| {
            let (commit, rest) = line.split_once(' ')?;
            let (when, what) = rest.split_once("@{")?.1.split_once('}')?;
            Some(Did { commit: commit.to_owned(), when: when.parse().ok()?, what: what.trim_start().to_owned() })
        };
        all.lines().map(one).collect::<Option<_>>().ok_or_else(|| Failed::new("git log", Why::Odd))
    }

    /// Whether something was made in it, as far as it says so itself: a commit by its log, or a stash. Also if it has lost its log, or never
    /// had one. But a bare one has none by itself.
    pub fn was_worked_in(&self, is_bare: bool) -> Result<bool> {
        let log = self.log()?;
        let has_log = !log.is_empty() || fs::metadata(Path::new(self.git).join("logs/HEAD")).is_ok_and(|about| about.len() > 0);
        let stash = self.run(&["for-each-ref", "--format=%(refname)", "refs/stash"])?;
        Ok(log.iter().any(Did::was_made) || !stash.is_empty() || !has_log && !is_bare)
    }

    /// The files of that commit, if it has it.
    pub fn files_of(&self, commit: &str) -> Result<Vec<String>> {
        if self.has(&[commit], "commit")? != [true] {
            return Ok(vec![]);
        }
        let all = self.run(&["ls-tree", "-r", "-z", "--name-only", commit])?;
        Ok(all.split_terminator('\0').map(str::to_owned).collect())
    }

    /// Those of these folders in that worktree of it that are no repositories of their own for it: first those that git ignores, then those
    /// of which it has all that is in them as its own files.
    pub fn passes_over<'b>(&self, worktree: &str, these: &[&'b str]) -> Result<[Vec<&'b str>; 2]> {
        let ask = |input: Option<&str>, args: &[&str]| self.ask(input, &["--work-tree", worktree], args);
        let ignored = said_or_no(ask(Some(&(these.join("\0") + "\0")), &["check-ignore", "-z", "--stdin"]))?.unwrap_or_default();
        let ignored: HashSet<&str> = ignored.split_terminator('\0').collect();
        let files = ask(None, &["ls-files", "-z"])?;
        let files: HashSet<&str> = files.split_terminator('\0').collect();
        let is_files = |one: &str| {
            let name = one.strip_prefix(worktree).map(|name| format!("{}/HEAD", name.trim_start_matches('/')));
            name.is_some_and(|name| files.contains(name.as_str()))
        };
        let (ignored, rest): (Vec<_>, Vec<_>) = these.iter().partition(|one| ignored.contains(**one));
        Ok([ignored, rest.into_iter().filter(|one| is_files(one)).collect()])
    }

    /// Where its files are, if its settings say that: as of a repository in another one.
    pub fn files_at(&self) -> Result<Option<String>> {
        let path = said_or_no(self.run(&["config", "-z", "--get", "core.worktree"]))?;
        Ok(path.map(|path| path.trim_end_matches('\0').to_owned()))
    }

    /// Whether that folder in that worktree is one of a repository of its own for it, as a submodule's.
    pub fn has_inner(&self, worktree: &str, name: &str) -> Result<bool> {
        let index = self.ask(None, &["--work-tree", worktree], &["ls-files", "-s", "-z"])?;
        let mut all = index.split_terminator('\0').filter_map(|line| line.split_once('\t'));
        Ok(all.any(|(about, its)| about.starts_with("160000") && its == name))
    }

    /// What isn't committed in that worktree of it, each file by itself. Not that one is gone: there is nothing to lose. And each folder
    /// that is a repository of its own for it: git says nothing of what is in there, whatever that is.
    pub fn uncommitted(&self, worktree: &str) -> Result<Vec<Change>> {
        let ask = |args: &[&str]| self.ask(None, &["--work-tree", worktree], args);
        // For what has changed in a repository in there, git would start another one by that one's settings. It's looked at by itself.
        let status = ["status", "--porcelain", "-z", "--no-renames", "--untracked-files=all", "--ignore-submodules=dirty"];
        let all = ask(&status)?;
        let is_gone = |line: &str| line.bytes().take(2).all(|c| c == b' ' || c == b'D');
        let all: Vec<&str> = all.split_terminator('\0').filter(|line| !is_gone(line)).collect();
        // By the first letter something was added, and by the second one that isn't what the file has now.
        let is_added = |line: &str| !line.starts_with([' ', '?']) && line.as_bytes().get(1) != Some(&b' ');
        let index = ask(&["ls-files", "-s", "-z"])?;
        let (mut added, mut inner): (HashMap<&str, Vec<String>>, Vec<&str>) = (HashMap::new(), vec![]);
        for line in index.split_terminator('\0') {
            // "<mode> <its name> <number>", a tab, and the file. A commit is that of a repository in there.
            let (about, name) = line.split_once('\t').ok_or_else(|| Failed::new("git ls-files", Why::Odd))?;
            match about.split(' ').nth(1) {
                Some(_) if about.starts_with("160000") => inner.push(name),
                Some(its) => added.entry(name).or_default().push(its.to_owned()),
                None => {}
            }
        }
        let change = |line: &str| {
            let name = line.get(3..)?;
            let added = added.get(name).filter(|_| is_added(line)).cloned().unwrap_or_default();
            Some(Change { line: line.to_owned(), name: name.to_owned(), added })
        };
        let mut all = all
            .into_iter()
            .map(|line| change(line).ok_or_else(|| Failed::new("git status", Why::Odd)))
            .collect::<Result<Vec<_>>>()?;
        // Somebody can have told git not to look at some of them: as S those, or with a small letter.
        let marked = ask(&["ls-files", "-v", "-z"])?;
        let marked = marked.split_terminator('\0').filter(|line| line.starts_with(|c: char| c == 'S' || c.is_ascii_lowercase()));
        let marked = marked.filter_map(|line| line.get(2..));
        // In the middle of a merge one is there up to three times.
        inner.dedup();
        let said: HashSet<String> = all.iter().map(|one| one.name.clone()).collect();
        let more = marked.filter(|name| !inner.contains(name)).chain(inner.iter().copied().filter(|name| !said.contains(*name)));
        all.extend(more.map(|name| Change { line: name.to_owned(), name: name.to_owned(), added: vec![] }));
        Ok(all)
    }
}

/// For --glob, which takes a name without a pattern in it for that of a folder.
fn pattern(names: &str) -> String {
    match names.char_indices().last() {
        Some((at, last)) if !names.contains('*') => format!("{}[{last}]", &names[..at]),
        _ => names.to_owned(),
    }
}

/// What git printed, or None if it said no: its status 1, where another one says that it couldn't look.
fn said_or_no(said: Result<String>) -> Result<Option<String>> {
    match said {
        Err(failed) if matches!(failed.why, Why::Ended(Some(1), _)) => Ok(None),
        said => said.map(Some),
    }
}

/// The commit that a line of a branch's log made, if it did, given as "<commit> <how>". A rebase says what it went onto: that's the
/// commit itself if there was nothing to take along.
pub fn made_here(line: &str) -> Option<&str> {
    let (commit, how) = line.split_once(' ')?;
    is_made(commit, how).then_some(commit)
}

fn is_made(commit: &str, how: &str) -> bool {
    let made = ["commit", "cherry-pick", "revert", "am"].iter().any(|made| how.starts_with(made));
    made || how.contains("(finish)") && !how.ends_with(commit)
}

/// What the skills keep with all branches, as "branch.<branch>.<name> <value>". git gives a setting's name in lower case.
pub struct Marks(String);

impl Marks {
    pub fn ask() -> Result<Self> {
        Ok(Marks(said_or_no(run(&["config", "--get-regexp", r"^branch\..*\.coord[a-z]+$"]))?.unwrap_or_default()))
    }

    /// Each branch with that one, there or gone, and what it says.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.0.lines().filter_map(move |line| {
            let (its, value) = line.split_once(' ')?;
            let (branch, mark) = its.strip_prefix("branch.")?.rsplit_once('.')?;
            mark.eq_ignore_ascii_case(name).then_some((branch, value))
        })
    }

    /// The one of that branch. Of several, the last one counts.
    pub fn of<'a>(&'a self, branch: &str, name: &'a str) -> Option<&'a str> {
        self.all(name).filter(|(its, value)| *its == branch && !value.is_empty()).map(|(_, value)| value).last()
    }
}

/// The branches that a lead has had reviewed from elsewhere, as in a clone: see heel-review's review.sh.
pub fn reviewed_for(lead: &str) -> Result<Vec<String>> {
    Ok(Marks::ask()?.all("coordLead").filter(|(_, its)| *its == lead).map(|(branch, _)| branch.to_owned()).collect())
}

/// The commit that the remote has of that branch now, or None if it hasn't.
pub fn pushed(branch: &str) -> Result<Option<String>> {
    let said = run(&["ls-remote", "origin", &format!("refs/heads/{branch}")])?;
    Ok(said.split('\t').next().filter(|commit| !commit.is_empty()).map(str::to_owned))
}

/// When that commit was made.
pub fn made(commit: &str) -> Option<f64> {
    run(&["show", "-s", "--format=%ct", commit]).ok()?.trim().parse().ok()
}

/// What git says of all branches at once, a line each.
pub struct Branches {
    marks: Marks,
    /// As "<branch> <commit>".
    pushed: String,
}

impl Branches {
    pub fn ask() -> Self {
        Branches::with(Marks::ask().unwrap_or(Marks(String::new())))
    }

    /// The same, where what git can't say may not look like nothing.
    pub fn surely_ask() -> Result<Self> {
        Marks::ask().map(Branches::with)
    }

    fn with(marks: Marks) -> Self {
        let refs = ["for-each-ref", "refs/remotes/origin", "--format=%(refname:lstrip=3) %(objectname)"];
        let pushed = run(&refs).unwrap_or_default();
        Branches { marks, pushed }
    }

    /// The one that the worktree in that folder is on.
    pub fn of(&self, path: &str) -> Branch {
        let (name, head) = at(path);
        Branch { head, ..self.named(&name) }
    }

    /// The names of all that one of these is kept with, such as coordhold. The branch can be gone.
    pub fn marked(&self, marks: &[&str]) -> Vec<&str> {
        let its = self.marks.0.lines().filter_map(|line| line.split(' ').next()?.strip_prefix("branch.")?.rsplit_once('.'));
        its.filter(|(_, mark)| marks.contains(mark)).map(|(name, _)| name).collect()
    }

    /// The one of that name, there or not, without its last commit.
    pub fn named(&self, name: &str) -> Branch {
        // Of several, the last one counts.
        let of = |lines: &str, start: &str| {
            let its = lines.lines().rev().find_map(|line| line.strip_prefix(start));
            its.filter(|_| !name.is_empty()).unwrap_or_default().to_owned()
        };
        let mark = |mark: &str| of(&self.marks.0, &format!("branch.{name}.{mark} "));
        Branch {
            name: name.to_owned(),
            head: String::new(),
            pushed: of(&self.pushed, &format!("{name} ")),
            checked: mark("coordchecked"),
            reviewed: mark("coordreviewed"),
            reviewer: mark("coordreview"),
            review_words: mark("coordreviewwords"),
            merge_words: mark("coordmergewords"),
            merge_at: mark("coordmergeat"),
            merge_when: mark("coordmergewhen"),
            hold: mark("coordhold"),
            hold_why: mark("coordholdwhy"),
            waits: mark("coordwaits"),
            waits_at: mark("coordwaitsat"),
        }
    }
}
