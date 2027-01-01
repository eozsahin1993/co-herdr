//! The clone, what is new for it, and the program of a version that it isn't at yet.

use super::logic::{self, builds, Builds, Commit, Got};
use crate::ask::lock::{self, Alone};
use crate::ask::{self, git};
use crate::system;
use crate::uninstall::logic::is_temporary;
use std::path::{Path, PathBuf};
use std::{fs, io};

const RUNS: &str =
    "https://api.github.com/repos/eozsahin1993/herdr-heel/actions/workflows/panes.yml/runs?branch=main&per_page=50";
const MAIN: &str = "refs/heads/main";

pub struct Clone<'a> {
    pub path: &'a str,
    git: git::At<'a>,
}

impl<'a> Clone<'a> {
    pub fn at(path: &'a str) -> Self {
        Clone { path, git: git::At(path) }
    }

    /// For this update alone, as long as that is kept. None if another one or an uninstall is at work on it.
    pub fn is_ours(&self) -> Option<Alone> {
        lock::folder_alone(Path::new(self.path))
    }

    pub fn is_one(&self) -> bool {
        self.git.is_clone()
    }

    pub fn branch(&self) -> Option<String> {
        self.git.on()
    }

    pub fn has_changes(&self) -> ask::Result<bool> {
        self.git.has_changes()
    }

    /// Whether what it's at is on a branch, here or at GitHub, or has a tag, so that it isn't lost once something else is checked out.
    pub fn is_kept(&self) -> ask::Result<bool> {
        Ok(!self.git.run_to_its_end(&["for-each-ref", "--count=1", "--contains", "HEAD"])?.is_empty())
    }

    /// The same once that tag is what the remote has under the name, which it can have given to another commit than the user.
    pub fn is_kept_without(&self, tag: &str) -> ask::Result<bool> {
        let name = format!("refs/tags/{tag}");
        let by = self.git.run_to_its_end(&["for-each-ref", "--format=%(refname)", "--contains", "HEAD"])?;
        if by.lines().any(|by| by != name) {
            return Ok(true);
        }
        Ok(!by.is_empty() && self.git.tag_at_remote(tag)? == self.git.commit(&name))
    }

    pub fn commit(&self, name: &str) -> Option<String> {
        self.git.commit(name)
    }

    // --- Main ---

    /// Not `git pull origin main`: that leaves the new versions' tags behind.
    pub fn fetches(&self) -> ask::Result<()> {
        self.git.run_to_its_end(&["fetch", "--quiet", "origin"]).map(drop)
    }

    /// The commits of GitHub's main that may be gone to, the newest first, and the one to stay at if none of them will do. It never goes
    /// back: not from what is checked out, and not on a main here that is further, as after a `git pull`.
    pub fn new_on_main(&self) -> ask::Result<(Vec<Commit>, Option<String>)> {
        // Not `main` alone, as a tag can have that name too.
        let further = self.git.commit(MAIN).is_some() && !self.git.is_in(MAIN, "HEAD");
        let parents = format!("{MAIN}^@");
        let mut not = vec!["rev-list", "--first-parent", "origin/main", "--not", "HEAD"];
        if further {
            not.push(&parents);
        }
        let mut commits: Vec<String> = self.git.run_to_its_end(&not)?.lines().map(str::to_owned).collect();
        if commits.is_empty() {
            // What is checked out has all of it, as a branch of one's own can.
            commits.push(self.git.run(&["rev-parse", "origin/main"])?.trim_end().to_owned());
        }
        let sources =
            |commit: &str| self.git.run(&["rev-parse", &format!("{commit}:dashboard"), &format!("{commit}:agents")]).ok();
        let commits = commits.into_iter().map(|commit| (sources(&commit), commit)).map(|(sources, commit)| (commit, sources));
        let commits = commits.collect();
        let stays = (!further && self.git.is_in("HEAD", "origin/main")).then(|| self.git.head().ok()).flatten();
        Ok((commits, stays))
    }

    /// How it stands with the programs of what main has since that commit, which has none yet. None if GitHub doesn't say.
    pub fn builds_after(&self, commit: &str) -> Option<Builds> {
        // Without a second try: it would begin the 15 seconds anew, for a sentence that is only a bit less exact without this.
        let runs = ask::run_to_its_end("curl", &["-fsSL", "--connect-timeout", "5", "--max-time", "15", RUNS]).ok()?;
        let new = self.git.run_to_its_end(&["rev-list", "--first-parent", &format!("{commit}..origin/main")]).ok()?;
        let mut new: Vec<String> = new.lines().map(str::to_owned).collect();
        if new.is_empty() {
            new.push(self.commit("origin/main")?); // that commit has all of it
        }
        builds(&serde_json::from_str(&runs).ok()?, &new)
    }

    /// Whether main here has commits that this one hasn't.
    pub fn is_main_beyond(&self, commit: &str) -> bool {
        self.git.commit(MAIN).is_some() && !self.git.is_in(MAIN, commit)
    }

    /// From anything else that is checked out. Main moves before it's gone to: else that would be the one from long ago for a moment, and
    /// for good if the next step failed. Nor would a main that isn't there yet be at the right commit. Never over a file of the user's.
    pub fn goes_to_main_at(&self, commit: &str) -> ask::Result<String> {
        self.git.run(&["branch", "--quiet", "--no-track", "--force", "main", commit])?;
        self.git.moves(&["checkout", "--quiet", "--no-overwrite-ignore", "main"])
    }

    /// With main checked out.
    pub fn moves_main_to(&self, commit: &str) -> ask::Result<String> {
        self.git.moves(&["merge", "--quiet", "--no-overwrite-ignore", "--ff-only", commit])
    }

    // --- The releases ---

    pub fn gets_tag(&self, tag: &str) -> ask::Result<()> {
        self.git.gets_tag(tag)
    }

    pub fn goes_to_tag(&self, tag: &str) -> ask::Result<String> {
        self.git.goes_to_tag(tag)
    }

    // --- The program ---

    /// Gets that version's program before the clone is at it, as its settings can't be read without, and the scripts that have moved into
    /// it can't run. All that decides which one that is, and how it's had, are that version's own scripts.
    pub fn gets_program_of(&self, version: &str) -> Got {
        let bin = Path::new(self.path).join("dashboard/bin");
        let its = self.commit(&format!("{version}^{{commit}}"));
        if its.is_some() && its == self.commit("HEAD") {
            return Got::It;
        }
        if !self.has_program_at(version) {
            return Got::It;
        }
        let next = match Next::new(&bin) {
            Ok(next) => next,
            Err(error) => return Got::Cant(format!("nothing can be written to {}: {error}", bin.display())),
        };
        self.unpacks_and_gets(version, &next.0, &bin).unwrap_or_else(|failed| {
            let said = failed.why.to_string();
            Got::Cant(if said.is_empty() { failed.to_string() } else { said })
        })
    }

    /// Whether it's one from after its settings had moved into a program. It has if git can't say.
    fn has_program_at(&self, version: &str) -> bool {
        let file = "dashboard/settings-program.sh";
        self.git.run(&["ls-tree", "--name-only", version, "--", file]).map_or(true, |found| !found.trim().is_empty())
    }

    fn unpacks_and_gets(&self, version: &str, next: &Path, bin: &Path) -> ask::Result<Got> {
        let (tar, folder) = (next.join("version.tar"), next.to_string_lossy());
        // Through a file: tar can end before git has written all, and into a pipe git would fail then.
        let how = ["archive", "--format=tar", "-o", &tar.to_string_lossy(), version, "dashboard", "agents"];
        self.git.run_to_its_end(&how)?;
        ask::run_to_its_end("tar", &["-xf", &tar.to_string_lossy(), "-C", &folder])?;
        let which = "source \"$0\" && printf %s \"$program\"";
        let program = ask::run("bash", &["-c", which, &format!("{folder}/dashboard/binary.sh")])?;
        let place = bin.join(Path::new(&program).file_name().unwrap_or_default());
        if ask::is_program(&place) {
            return Ok(Got::It);
        }
        let fetch = format!("{folder}/dashboard/fetch.sh");
        // Not by `env`, which takes a path with a `=` in it for one more variable.
        let end = ask::end_tied("bash", &["-c", "HEEL_RAN='heel update' exec \"$0\"", &fetch])?;
        let got = logic::got(end.status, &format!("{}{}", String::from_utf8_lossy(&end.out), end.words));
        if end.status == Some(0) {
            if let Err(error) = fs::rename(&program, &place) {
                return Ok(Got::Cant(format!("{}: {error}", place.display())));
            }
        }
        Ok(got)
    }
}

/// A folder for the next version, in the one of the programs, so that its program only has to be moved then. It goes with this.
struct Next(PathBuf);

impl Next {
    fn new(bin: &Path) -> io::Result<Self> {
        // Never with the folder above it: if that isn't there, Heel was taken away meanwhile.
        match fs::create_dir(bin) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            made => made?,
        }
        clears_left(bin);
        system::new_folder(bin, "next.").map(Next)
    }
}

/// What updates that were killed have left there: nobody else knows of it. An older Heel has no lock that says whether one is still at it, so
/// only after a day, and only what an update puts there.
fn clears_left(bin: &Path) {
    let all =
        |folder: &Path| -> Vec<PathBuf> { fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect() };
    let name = |file: &Path| file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let is_its = |file: &PathBuf| ["version.tar", "dashboard", "agents"].contains(&name(file).as_str());
    for one in all(bin) {
        if is_temporary(&name(&one), "next.") && system::is_old_folder(&one) && all(&one).iter().all(is_its) {
            let _ = fs::remove_dir_all(one);
        }
    }
}

impl Drop for Next {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
