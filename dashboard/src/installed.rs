//! Where Heel's own files are: the settings, and in state/ what the scripts and the program remember. bin/installed.sh says it for the
//! scripts, with the same words for the same folder: see the test here.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::{env, fs};

/// What that depends on.
struct Around {
    home: Option<OsString>,
    config: Option<OsString>,
    state: Option<OsString>,
    /// Never a folder outside this one, as in the tests: such as the user's real settings.
    only: Option<OsString>,
}

/// The folder, or why there is none.
pub fn folder() -> Result<PathBuf, String> {
    Around::now().folder()
}

/// Where an install makes the folders. The last two are only there once it did.
pub struct Places {
    pub home: PathBuf,
    /// The folder.
    pub data: PathBuf,
    /// The same at home. That's a link to it where there is another XDG_CONFIG_HOME.
    pub at_home: PathBuf,
    /// Where its state/ leads: what is only this computer's.
    pub state: PathBuf,
}

impl Places {
    /// With ~ for the home folder.
    pub fn short(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rest) if rest != Path::new("") => format!("~/{}", rest.display()),
            _ => path.display().to_string(),
        }
    }
}

/// These places, or why there are none.
pub fn places() -> Result<Places, String> {
    let around = Around::now();
    let (data, home) = (around.folder()?, around.home.as_ref().map(PathBuf::from).unwrap_or_default());
    let state = in_set(&around.state).unwrap_or_else(|| home.join(".local/state/heel"));
    around.keep_in(&state)?;
    Ok(Places { at_home: home.join(".config/heel"), data, state, home })
}

/// Why that folder may not be changed, if it's outside of the one that all has to stay in.
pub fn may_use(folder: &Path) -> Result<(), String> {
    Around::now().keep_in(folder)
}

impl Around {
    fn now() -> Self {
        let set = |name| env::var_os(name).filter(|set| !set.is_empty());
        Around { home: set("HOME"), config: set("XDG_CONFIG_HOME"), state: set("XDG_STATE_HOME"), only: set("HEEL_ONLY_IN") }
    }

    fn folder(&self) -> Result<PathBuf, String> {
        // Never the one that the system knows for this user: who tries something without a HOME means none of theirs.
        let home = self.home.as_ref().filter(|home| !home.is_empty()).map(Path::new);
        let home = home.ok_or("Heel: HOME isn't set, so nobody can tell where Heel's files are")?;
        // Not every program that runs this has the same XDG_CONFIG_HOME, so the one at home is a link to it then, and counts
        // without one of its own. The role's link is there once install.sh is done: a folder without it isn't in use yet.
        let at_home = home.join(".config/heel");
        let is_used = |folder: &Path| folder.join("coordinator.md").is_symlink();
        let set = in_set(&self.config).filter(|folder| is_used(folder) || !is_used(&at_home));
        let folder = set.unwrap_or(at_home);
        self.keep_in(&folder)?;
        let state = folder.join("state");
        if state.exists() {
            self.keep_in(&state)?;
        } else if let Ok(place) = fs::read_link(&state) {
            // People clear such folders, and nobody makes one that a link leads to.
            let new = in_set(&self.state).unwrap_or_else(|| home.join(".local/state/heel"));
            let goes_back = self.only.is_some() && place.components().any(|part| part == Component::ParentDir);
            if (place == new || place.starts_with(home)) && !goes_back {
                self.keep_in(&place)?;
                let _ = fs::create_dir_all(place);
            }
        }
        Ok(folder)
    }

    /// Of a path that isn't there yet, the folder it would be made in counts.
    fn keep_in(&self, path: &Path) -> Result<(), String> {
        let Some(only) = &self.only else { return Ok(()) };
        let there = path.ancestors().find(|folder| folder.is_dir()).unwrap_or(path);
        let is_in = match fs::canonicalize(only) {
            Ok(only) => fs::canonicalize(there).unwrap_or_else(|_| there.to_owned()).starts_with(only),
            Err(_) => path.starts_with(only), // neither is there: by their names
        };
        if is_in {
            return Ok(());
        }
        let (path, only) = (path.display(), only.to_string_lossy());
        Err(format!("Heel: {path} is outside {only} (HEEL_ONLY_IN), so nothing was read or written"))
    }
}

/// An empty or a relative one doesn't count: it would be another folder wherever this runs.
fn in_set(folder: &Option<OsString>) -> Option<PathBuf> {
    folder.as_ref().map(Path::new).filter(|folder| folder.is_absolute()).map(|folder| folder.join("heel"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// What bin/installed.sh and the program say of the same home folder, one after the other, and whether each made the folder that
    /// state/ leads to. It's made up anew for each of them.
    fn both(name: &str, make: impl Fn(&Path) -> Around) -> Result<PathBuf, String> {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let folder = format!("heel-installed-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
        let root = env::temp_dir().canonicalize().unwrap().join(folder);
        let look = |say: &dyn Fn(&Around) -> Result<PathBuf, String>| {
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("home/.config")).unwrap();
            let said = say(&make(&root));
            let made = ["home/.local/state/heel", "state/heel", "home/mine", "else"].map(|place| root.join(place).is_dir());
            (said, made)
        };
        let shell = look(&|around| {
            let mut script = Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../bin/installed.sh"));
            for (name, set) in [
                ("HOME", &around.home),
                ("XDG_CONFIG_HOME", &around.config),
                ("XDG_STATE_HOME", &around.state),
                ("HEEL_ONLY_IN", &around.only),
            ] {
                match set {
                    Some(set) => script.env(name, set),
                    None => script.env_remove(name),
                };
            }
            let end = script.output().unwrap();
            let text = |text| String::from_utf8(text).unwrap().trim_end().to_owned();
            if end.status.success() {
                Ok(text(end.stdout).into())
            } else {
                Err(text(end.stderr))
            }
        });
        assert_eq!(look(&Around::folder), shell, "{name}");
        fs::remove_dir_all(&root).unwrap();
        shell.0.map(|folder| folder.strip_prefix(&root).unwrap().to_owned())
    }

    fn at(root: &Path) -> Around {
        Around { home: Some(root.join("home").into()), config: None, state: None, only: None }
    }

    /// A folder of that name with the role's link, as install.sh leaves it.
    fn used(root: &Path, name: &str) {
        fs::create_dir_all(root.join(name)).unwrap();
        symlink("/the/role", root.join(name).join("coordinator.md")).unwrap();
    }

    #[test]
    fn it_is_the_same_folder_as_for_the_scripts() {
        let config = |root: &Path, set: &str| Around { config: Some(root.join(set).into()), ..at(root) };
        let home = Ok(PathBuf::from("home/.config/heel"));
        let set = Ok(PathBuf::from("config/heel"));
        assert_eq!(both("at home", at), home);
        assert_eq!(both("elsewhere", |root| config(root, "config")), set);
        assert_eq!(both("with a slash", |root| Around { home: Some(root.join("home/").into()), ..config(root, "config/") }), set);
        for odd in ["", "a/folder", "."] {
            assert_eq!(both(odd, |root| Around { config: Some(odd.into()), state: Some(odd.into()), ..at(root) }), home);
        }
        let in_use = |name: &'static [&str]| {
            both("in use", move |root| {
                name.iter().for_each(|name| used(root, name));
                config(root, "config")
            })
        };
        assert_eq!(in_use(&["home/.config/heel"]), home);
        assert_eq!(in_use(&["config/heel"]), set);
        assert_eq!(in_use(&["config/heel", "home/.config/heel"]), set);
        for home in [None, Some("".into())] {
            assert!(both("no home", |root| Around { home: home.clone(), ..config(root, "config") }).is_err());
        }
    }

    #[test]
    fn what_the_state_leads_to_is_made_again_but_nowhere_else() {
        let leads = |to: &'static str, state: Option<&'static str>, only: Option<&'static str>| {
            both(to, move |root| {
                fs::create_dir_all(root.join("home/.config/heel")).unwrap();
                symlink(root.join(to), root.join("home/.config/heel/state")).unwrap();
                let set = |name: Option<&str>| name.map(|name| root.join(name).into());
                Around { state: set(state), only: set(only), ..at(root) }
            })
        };
        for (to, state, only) in [
            ("home/.local/state/heel", None, None),
            ("home/mine", None, None),
            ("state/heel", Some("state"), None),
            ("else", None, None), // such as another machine's
            ("home/../state/heel", Some("home/../state"), None),
            ("home/none/../../else", None, Some("home")),
            ("home/mine", Some("state"), Some("home")),
        ] {
            assert!(leads(to, state, only).is_ok(), "{to}");
        }
        assert!(leads("state/heel", Some("state"), Some("home")).unwrap_err().contains("/state/heel is outside "));
    }

    #[test]
    fn nothing_outside_of_heel_only_in_is_touched() {
        let only = |home: &'static str, only: &'static str| {
            both(only, move |root| {
                fs::create_dir_all(root.join("home2")).unwrap();
                symlink(root.join("home"), root.join("link")).unwrap();
                Around { home: Some(root.join(home).into()), only: Some(root.join(only).into()), ..at(root) }
            })
        };
        assert!(only("home", "home").is_ok() && only("home", ".").is_ok());
        // The folder itself may be reached through a link, as /tmp is on macOS.
        assert!(only("link", "link").is_ok() && only("link", "home").is_ok() && only("home", "link").is_ok());
        for (home, folder) in [("home", "home2"), ("home2", "home"), ("home", "none"), ("link", "home2"), ("no/home", "home")] {
            assert!(only(home, folder).unwrap_err().contains("is outside "), "{home} {folder}");
        }
        assert!(only("none/home", "none").is_ok());
        // Nor is it where a link leads there from inside.
        let linked = both("linked", |root| {
            fs::create_dir_all(root.join("real")).unwrap();
            symlink(root.join("real"), root.join("home/.config/heel")).unwrap();
            Around { only: Some(root.join("home").into()), ..at(root) }
        });
        assert!(linked.unwrap_err().contains("/home/.config/heel is outside "));
        // As in a copy of the real folder: its state/ is a link to the real one.
        for (state, is_fine) in [("real", false), ("home/real", true)] {
            let copied = both(state, |root| {
                fs::create_dir_all(root.join(state)).unwrap();
                fs::create_dir_all(root.join("home/.config/heel")).unwrap();
                symlink(root.join(state), root.join("home/.config/heel/state")).unwrap();
                Around { only: Some(root.join("home").into()), ..at(root) }
            });
            assert_eq!(copied.is_ok(), is_fine, "{copied:?}");
        }
    }
}
