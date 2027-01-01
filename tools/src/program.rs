//! For panes.yml, on main: Heel's program as the release `panes-<checksum of its sources>`, where dashboard/fetch.sh looks for it, and
//! the file `key` of the release `panes-newest`, for whoever has no checkout yet to take that checksum from. Needs GH_TOKEN and GH_REPO.
//!
//!     tools/run.sh program publish <folder>    those in that folder, one for each machine
//!     tools/run.sh program newest              which one is main's

use crate::run::{asked, command, git, goes, key_of, needs, pause, quietly, root, Done, Folder, Stop};
use std::fs;
use std::path::Path;

fn is_there(release: &str) -> bool {
    quietly(&mut command("gh", ["release", "view", release])).is_some()
}

fn or_stop(it_went: bool) -> Done {
    if it_went {
        Ok(())
    } else {
        Err(Stop::said())
    }
}

/// The sum of a file, as SHA256SUMS has it.
pub fn sum_of(file: &Path) -> Option<String> {
    let sum = quietly(&mut command("sha256sum", [file])).or_else(|| quietly(command("shasum", ["-a", "256"]).arg(file)))?;
    sum.split_whitespace().next().map(str::to_owned)
}

pub fn publish(folder: &str) -> Done {
    let key = key_of(&root())?;
    let tag = format!("panes-{key}");
    if is_there(&tag) {
        println!("{tag} is there already");
        return Ok(());
    }
    let folder = Path::new(folder);
    let mut programs: Vec<_> = fs::read_dir(folder)?.flatten().map(|one| one.path()).collect();
    programs.retain(|one| one.file_name().is_some_and(|name| name.to_string_lossy().starts_with("heel-")));
    programs.sort();
    if programs.is_empty() {
        return Err(Stop::new(format!("there is no program in {}", folder.display()), 1));
    }
    let mut sums = String::new();
    for one in &programs {
        let sum = sum_of(one).ok_or_else(|| Stop::new(format!("can't tell the checksum of {}", one.display()), 1))?;
        sums += &format!("{sum}  {}\n", one.file_name().unwrap_or_default().to_string_lossy());
    }
    print!("{sums}");
    let file = folder.join("SHA256SUMS");
    fs::write(&file, sums)?;
    // A prerelease: the program of one version of the sources, and no release of Heel.
    let title = format!("Panes {key}");
    let notes = "Heel's program, for the checkouts that have these sources. install.sh gets it by itself.";
    let commit = needs("GITHUB_SHA")?;
    let new = ["release", "create", &tag, "--target", &commit, "--prerelease", "--title", &title, "--notes", notes];
    or_stop(goes(command("gh", new).args(programs).arg(file)))
}

/// That of main as it is now, and not of this checkout: this run may be late, and another one may never come. Not before its program is
/// out: then its own run says it.
pub fn newest() -> Done {
    let folder = Folder::new()?;
    let (main, archive) = (folder.path().join("main"), folder.path().join("main.tar"));
    fs::create_dir(&main)?;
    or_stop(goes(&mut git(&["fetch", "--quiet", "--depth", "1", "origin", "main"])))?;
    or_stop(goes(git(&["archive", "-o"]).arg(&archive).args(["FETCH_HEAD", "dashboard", "agents"])))?;
    or_stop(goes(command("tar", ["xf"]).arg(&archive).arg("-C").arg(&main)))?;
    let key = key_of(&main)?;
    if !is_there(&format!("panes-{key}")) {
        println!("main's program isn't out yet: {key}");
        return Ok(());
    }
    if !is_there("panes-newest") {
        let commit = needs("GITHUB_SHA")?;
        let notes = "Which of the panes-… releases has the program of main: its key is in the file below.";
        let new = [
            "release",
            "create",
            "panes-newest",
            "--target",
            &commit,
            "--prerelease",
            "--title",
            "Newest panes",
            "--notes",
            notes,
        ];
        or_stop(goes(&mut command("gh", new)))?;
    }
    let file = folder.path().join("key");
    fs::write(&file, format!("{key}\n"))?;
    // It takes the old file away first, so it may not end there.
    for wait in [5, 20, 60, 0] {
        if asked(command("gh", ["release", "upload", "panes-newest"]).arg(&file).arg("--clobber")).is_some() {
            return Ok(());
        }
        pause(wait);
    }
    Err(Stop::said())
}
