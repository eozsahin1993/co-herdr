//! Heel as it is on a user's computer: a clone of this checkout, its program as CI publishes it, and a home folder.

use crate::check::{root, Check};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// What is on every computer, or belongs to what runs there.
const SYSTEMS: &str = "bash sh env echo cat cp mv rm mkdir rmdir chmod ln ls find head tail sed awk grep egrep tr cut sort uniq paste \
    wc date sleep touch mktemp pwd dirname basename readlink tar gzip gunzip unzip shasum sha256sum cmp diff cksum id uname kill tee \
    xargs printf expr seq stat ps df nohup perl setsid python3 python ldd getconf stty sysctl xcrun xcode-select";

/// The program of this checkout. After a change of its sources it's built first.
pub fn program() -> &'static str {
    static PROGRAM: OnceLock<String> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let root = root();
        let asks = r#"source "$1/dashboard/binary.sh"; echo "$program""#;
        let out = Command::new("bash").args(["-c", asks, "_"]).arg(&root).output().expect("there is a bash");
        let program = String::from_utf8_lossy(&out.stdout).trim_end().to_owned();
        if !Path::new(&program).is_file() {
            let built = Command::new(root.join("dashboard/build.sh")).stdin(Stdio::null()).status();
            assert!(built.is_ok_and(|status| status.success()), "couldn't build Heel's program");
        }
        program
    })
}

/// The path of a file of this checkout.
pub fn here(name: &str) -> String {
    root().join(name).to_string_lossy().into_owned()
}

/// The names of what is in that folder, in order.
pub fn names(folder: impl AsRef<Path>) -> Vec<String> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<String> = all.map(|one| one.file_name().to_string_lossy().into_owned()).collect();
    all.sort();
    all
}

/// Where that link leads to, or nothing if it's none.
pub fn link(file: impl AsRef<Path>) -> String {
    fs::read_link(file).map(|to| to.to_string_lossy().into_owned()).unwrap_or_default()
}

/// As `ln -s`, with the folder that it's in.
#[track_caller]
pub fn links(to: impl AsRef<Path>, file: impl AsRef<Path>) {
    let file = file.as_ref();
    fs::create_dir_all(file.parent().expect("it's in a folder")).expect("can't make its folder");
    std::os::unix::fs::symlink(to, file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
}

/// All that is in a folder, with what is in the files and where the links lead to.
#[derive(PartialEq)]
pub struct Snapshot(Vec<String>);

impl Snapshot {
    pub fn of(folder: impl AsRef<Path>) -> Self {
        let (mut all, mut folders) = (Vec::new(), vec![folder.as_ref().to_owned()]);
        while let Some(folder) = folders.pop() {
            all.push(folder.display().to_string());
            for one in fs::read_dir(&folder).into_iter().flatten().flatten().map(|one| one.path()) {
                let path = one.display();
                if one.is_symlink() {
                    all.push(format!("{path} -> {}", link(&one)));
                } else if one.is_dir() {
                    folders.push(one);
                } else {
                    let mut hash = DefaultHasher::new();
                    fs::read(&one).map_err(|error| error.to_string()).hash(&mut hash);
                    all.push(format!("{path} {:x}", hash.finish()));
                }
            }
        }
        all.sort();
        Snapshot(all)
    }

    /// But for what git keeps for itself, which can change by a look at it.
    pub fn without_git(self) -> Self {
        Snapshot(self.0.into_iter().filter(|line| !line.contains("/.git/")).collect())
    }

    /// Nothing there has changed since then.
    #[track_caller]
    pub fn is(&self, now: &Snapshot) {
        let only = |of: &Snapshot, other: &Snapshot| -> String {
            of.0.iter().filter(|line| !other.0.contains(line)).map(|line| format!("\n  {line}")).collect()
        };
        assert!(self == now, "before:{}\nnow:{}", only(self, now), only(now, self));
    }
}

impl Check {
    /// What HOME is now.
    pub fn home(&self) -> PathBuf {
        self.var("HOME").into()
    }

    /// The path of something in it.
    pub fn in_home(&self, name: &str) -> String {
        self.home().join(name).to_string_lossy().into_owned()
    }

    pub fn of_home(&self) -> Snapshot {
        Snapshot::of(self.home())
    }

    /// Another one, which is empty.
    pub fn has_a_new_home(&self, name: &str) {
        let home = self.t.join(name);
        fs::create_dir(&home).expect("can't make a home");
        self.set("XDG_CONFIG_HOME", home.join(".config").to_string_lossy());
        self.set("HOME", home.to_string_lossy());
    }

    /// Else the install would want to fetch it.
    pub fn has_herdrs_skill(&self) {
        self.write(self.in_home(".claude/skills/herdr/SKILL.md"), "skill\n");
    }

    /// This checkout in that folder, as a clone would be.
    pub fn copies(&self, folder: impl AsRef<Path>) -> String {
        self.copies_by("git", folder)
    }

    /// The same where the PATH may have no git, or not the real one.
    pub fn copies_by(&self, git: &str, folder: impl AsRef<Path>) -> String {
        let folder = self.t.join(folder).to_string_lossy().into_owned();
        let copies = r#"mkdir -p "$2" && cd "$1" && "$3" ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null | tar xf - -C "$2""#;
        self.tells(["bash", "-c", copies, "_", &root().to_string_lossy(), &folder, git]);
        folder
    }

    /// What the program of that clone is named after.
    pub fn key_of(&self, clone: &str) -> String {
        self.tells(["bash", "-c", r#"source "$1/dashboard/binary.sh"; echo "$program_key""#, "_", clone])
    }

    /// A program for that clone, as CI publishes it, where its fetch.sh looks for it.
    pub fn publishes(&self, clone: &str) {
        let sum = self.tells(["shasum", "-a", "256", program()]);
        self.publishes_with(clone, sum.split(' ').next().expect("it's first"));
    }

    /// The same with that checksum, right or wrong.
    pub fn publishes_with(&self, clone: &str, sum: &str) {
        self.puts_at_github(&self.key_of(clone), program(), sum);
    }

    /// This file as the program of that key.
    pub fn puts_at_github(&self, key: &str, file: &str, sum: &str) {
        self.set("HEEL_PANES_URL", format!("file://{}", self.at("panes")));
        let (folder, mut sums) = (format!("panes/panes-{key}"), String::new());
        for machine in ["macos-arm64", "macos-x86_64", "linux-arm64", "linux-x86_64"] {
            sums += &format!("{sum}  heel-{machine}\n");
        }
        self.write(format!("{folder}/SHA256SUMS"), sums);
        for machine in ["macos-arm64", "macos-x86_64", "linux-arm64", "linux-x86_64"] {
            fs::copy(file, self.t.join(&folder).join(format!("heel-{machine}"))).expect("can't copy the program");
        }
    }

    /// What is in the folder of its program, but for the note that nobody has installed from it yet.
    pub fn in_bin(&self, clone: &str) -> String {
        names(format!("{clone}/dashboard/bin")).into_iter().filter(|name| name != "unused").collect::<Vec<_>>().join(" ")
    }

    /// A command of that name in `bin/` of the check's folder. It's only on the PATH with `with_bin`.
    pub fn tool(&self, name: &str, text: &str) {
        self.script(format!("bin/{name}"), text);
    }

    /// To stand before a command: those come first then.
    pub fn with_bin(&self) -> String {
        format!("PATH={}:{}", self.at("bin"), self.var("PATH"))
    }

    /// From here on, besides the made-up ones, there are only the system's own commands and these: as links in a folder of the check. So
    /// nothing that runs can come upon what is installed on this computer, above all its Heel.
    pub fn has_only(&self, tools: &[&str]) {
        self.links_systems("tools", tools, &[]);
        self.set("PATH", format!("{}:{}", root().join("tests/fakes").display(), self.at("tools")));
    }

    /// Those links, in a new folder of the check: to the system's own commands and some more, but not to these.
    pub fn links_systems(&self, folder: &str, and: &[&str], but: &[&str]) {
        let (path, fakes, folder) = (self.var("PATH"), root().join("tests/fakes"), self.t.join(folder));
        fs::create_dir(&folder).expect("can't make the folder");
        for name in SYSTEMS.split_whitespace().chain(and.iter().copied()).filter(|name| !but.contains(name)) {
            let mut all = std::env::split_paths(&path).filter(|folder| *folder != fakes).map(|folder| folder.join(name));
            if let Some(file) = all.find(|file| file.is_file()) {
                std::os::unix::fs::symlink(file, folder.join(name)).expect("can't link it");
            }
        }
    }

    /// That of root may do anything, so nothing can be in its way.
    pub fn is_root(&self) -> bool {
        self.tells("id -u") == "0"
    }

    /// Where the real command of that name is, past the made-up ones.
    pub fn real(&self, name: &str) -> String {
        let fakes = root().join("tests/fakes");
        let path = self.var("PATH");
        let mut all = std::env::split_paths(&path).filter(|folder| *folder != fakes).map(|folder| folder.join(name));
        all.find(|file| file.is_file()).unwrap_or_else(|| panic!("there is no {name}")).to_string_lossy().into_owned()
    }

    /// No folder of it, link or file.
    #[track_caller]
    pub fn is_gone(&self, name: impl AsRef<Path>) {
        assert!(!self.has_file(&name), "it's still there: {}", name.as_ref().display());
    }

    /// The output has each of these.
    #[track_caller]
    pub fn has_all(&self, texts: &[&str]) {
        texts.iter().for_each(|text| self.has(text));
    }
}
