//! The real git around a test, for what no made-up one could show: what a worktree or a branch really loses. Its project "app" is a
//! clone of a bare repository, both in the test's own folder, and git knows nothing there of whoever runs the tests.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::{env, fs};

/// Where the clone has the address of the other one, which is another one for each test.
const CONFIG: &str = "code/app/.git/config";

/// Every file of both, by its path from the test's folder.
type Files = Vec<(PathBuf, Vec<u8>)>;

/// Lays out both in that folder, and gives git's environment there. They are made once for all tests, as git takes several times as
/// long as writing its files. `at` is the time that its commits have from then on, if it isn't the real one.
pub fn lay_out(root: &Path, at: Option<f64>) -> BTreeMap<OsString, OsString> {
    static MADE: OnceLock<(PathBuf, Files)> = OnceLock::new();
    let (first, files) = MADE.get_or_init(|| {
        let first = env::temp_dir().canonicalize().unwrap().join(format!("heel-repos-{}", std::process::id()));
        drop(fs::remove_dir_all(&first)); // of one that was stopped right here, and had the same number
        fs::create_dir(&first).unwrap();
        make(&first, at);
        let mut files = vec![];
        read(&first, &first, &mut files);
        fs::remove_dir_all(&first).unwrap();
        (first, files)
    });
    for (path, bytes) in files {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        if path == Path::new(CONFIG) {
            let config = String::from_utf8(bytes.clone()).unwrap();
            fs::write(file, config.replace(&*first.to_string_lossy(), &root.to_string_lossy())).unwrap();
        } else {
            fs::write(file, bytes).unwrap();
        }
    }
    environment(root, at)
}

fn environment(root: &Path, at: Option<f64>) -> BTreeMap<OsString, OsString> {
    // Its own upkeep would go on in the background, when the test is over and its folder is going.
    fs::write(root.join(".gitconfig"), "[maintenance]\nauto = false\n[gc]\nauto = 0\n[receive]\nautogc = false\n").unwrap();
    let mut all = BTreeMap::from([("PATH".into(), path().clone()), ("HOME".into(), root.into())]);
    for (name, value) in [("LC_ALL", "C"), ("GIT_CONFIG_NOSYSTEM", "1"), ("GIT_TERMINAL_PROMPT", "0")] {
        all.insert(name.into(), value.into());
    }
    for who in ["AUTHOR", "COMMITTER"] {
        all.insert(format!("GIT_{who}_NAME").into(), "Test".into());
        all.insert(format!("GIT_{who}_EMAIL").into(), "test@example.com".into());
        if let Some(at) = at {
            all.insert(format!("GIT_{who}_DATE").into(), format!("{at:.0} +0000").into());
        }
    }
    all
}

/// The PATH with the real git in front. On a Mac /usr/bin/git can be a stub, which looks for that one at each call: slowly, in a home
/// folder that it doesn't know.
fn path() -> &'static OsString {
    static PATH: OnceLock<OsString> = OnceLock::new();
    PATH.get_or_init(|| {
        let path = env::var_os("PATH").unwrap_or_default();
        let found = Command::new("xcrun")
            .args(["-f", "git"])
            .output()
            .ok()
            .filter(|end| cfg!(target_os = "macos") && end.status.success());
        let real = found.map(|end| PathBuf::from(String::from_utf8_lossy(&end.stdout).trim_end()));
        let folder = real.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        env::join_paths(folder.into_iter().chain(env::split_paths(&path))).unwrap()
    })
}

fn make(root: &Path, at: Option<f64>) {
    let set = environment(root, at);
    let git = |folder: &str, args: &str| {
        let end =
            Command::new("git").env_clear().envs(&set).current_dir(root.join(folder)).args(args.split(' ')).output().unwrap();
        assert!(end.status.success(), "git {args}: {}", String::from_utf8_lossy(&end.stderr));
    };
    git("", "init -q --bare --template= origin.git");
    git("origin.git", "symbolic-ref HEAD refs/heads/main");
    git("", "init -q --template= code/app");
    git("code/app", "symbolic-ref HEAD refs/heads/main");
    git("code/app", "commit -q --allow-empty -m first");
    git("code/app", &format!("remote add origin {}/origin.git", root.display()));
    git("code/app", "push -q -u origin main");
    git("code/app", "remote set-head origin main");
}

fn read(root: &Path, folder: &Path, files: &mut Files) {
    for one in fs::read_dir(folder).unwrap() {
        let path = one.unwrap().path();
        if path.is_dir() {
            read(root, &path, files);
        } else {
            files.push((path.strip_prefix(root).unwrap().to_owned(), fs::read(&path).unwrap()));
        }
    }
}
