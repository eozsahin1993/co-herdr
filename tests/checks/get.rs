//! get.sh, the script that people pipe into their shell, on a made-up computer: what is on it is only what a check puts there. Homebrew,
//! the downloads and the tools they bring are stand-ins, and so is the release of Heel, which is this checkout. `tools/run.sh
//! from-nothing` does it with the real ones.

use crate::check::{root, until, Check, Words};
use crate::heel::{here, link, links, names, program, Snapshot};
use std::fs;
use std::ops::Deref;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

/// A new, empty home, and a PATH with only the system's own tools and some more, all in `bin/`.
struct Machine {
    check: Check,
    git: String,
    jq: String,
}

impl Deref for Machine {
    type Target = Check;
    fn deref(&self) -> &Check {
        &self.check
    }
}

/// What someone types, each after the text that it follows. No key in herdr, which is a question of its own.
const YES_TO_ALL: &[&str] = &["Go ahead?", r"\r", "A key for it", r"n\r"];
const YES: &[&str] = &["Go ahead?", r"\r"];
const NO: &[&str] = &["Go ahead?", r"n\r"];
const NO_KEY: &[&str] = &["A key for it", r"n\r"];
const NOTHING: &[&str] = &[];
/// All that Heel needs.
const TOOLS: &[&str] = &["git", "jq", "herdr", "gh", "claude"];

/// One that has those tools.
fn machine(tools: &[&str]) -> Machine {
    machine_in("machine", tools)
}

fn machine_in(home: &str, tools: &[&str]) -> Machine {
    let check = Check::new();
    let (git, jq, curl) = (check.real("git"), check.real("jq"), check.real("curl"));
    check.links_systems("bin", &[], &["xcrun", "xcode-select"]);
    for folder in ["web", "got", "tmp"] {
        fs::create_dir(check.at(folder)).unwrap();
    }
    let m = Machine { check, git, jq };
    m.has_a_web(&curl);
    tools.iter().for_each(|tool| m.puts(tool, "bin"));
    m.has_heel_at_github();
    m.has_a_new_home(home);
    m.set("HERDR_CONFIG_PATH", m.in_home(".config/herdr/config.toml"));
    m.set("TMPDIR", m.at("tmp"));
    m.set("SHELL", "/bin/zsh");
    m.set("PATH", m.at("bin"));
    m.cd(m.home());
    m
}

fn is_a_mac() -> bool {
    std::env::consts::OS == "macos"
}

/// As `uname -m` says it on a Mac. On Linux it's aarch64, which get.sh takes for the same.
fn kind() -> &'static str {
    if std::env::consts::ARCH == "aarch64" {
        "arm64"
    } else {
        "x86_64"
    }
}

impl Machine {
    // --- What is on it ---

    /// A stand-in for that tool, or the real one where Heel's own scripts need it.
    fn puts(&self, tool: &str, folder: &str) {
        let text = match tool {
            "git" => self.git_that(""),
            "jq" => format!("#!/bin/sh\nexec '{}' \"$@\"\n", self.jq),
            "herdr" => HERDR.replace("$FAKE", &self.at("fake")),
            "gh" => GH.replace("$FAKE", &self.at("fake")),
            _ => format!("#!/bin/sh\necho \"{tool} version 1.2.3\"\n"),
        };
        self.script(format!("{folder}/{tool}"), &text);
    }

    /// Real git that first does this.
    fn git_that(&self, first: &str) -> String {
        format!("#!/bin/sh\necho \"git $*\" >>'{}'\n{first}\nexec '{}' \"$@\"\n", self.at("fake/calls"), self.git)
    }

    /// Never through a link: what is there can be one to the system's own.
    fn tool(&self, name: &str, text: &str) {
        let file = self.at(&format!("bin/{name}"));
        let _ = fs::remove_file(&file);
        self.script(file, text);
    }

    fn has_no(&self, tool: &str) {
        fs::remove_file(self.at(&format!("bin/{tool}"))).unwrap();
    }

    /// Here too, with a folder that it may write in.
    fn has_homebrew(&self) {
        fs::create_dir(self.at("cellar")).unwrap();
        self.tool("brew", &BREW.replace("$FAKE", &self.at("fake")).replace("$T", &self.at("")));
    }

    /// Of another system. What it runs is for that one too, so this is only for what stops before.
    fn is_a(&self, system: &str, kind: &str) {
        self.tool("uname", &format!("#!/bin/sh\n[ \"$1\" = -m ] && echo {kind} || echo {system}\n"));
    }

    /// The addresses that get.sh asks, in `web/`, and a curl that only knows those.
    fn has_a_web(&self, curl: &str) {
        TOOLS.iter().for_each(|tool| self.puts(tool, "got"));
        self.tool(
            "curl",
            &CURL.replace("$FAKE", &self.at("fake")).replace("$REAL", curl).replace("$T", self.t.to_str().unwrap()),
        );
        let got = self.at("got");
        let herdr = format!("mkdir -p \"$HERDR_INSTALL_DIR\" && cp '{got}/herdr' \"$HERDR_INSTALL_DIR/herdr\"\n");
        self.write("web/herdr.dev/install.sh", herdr);
        let claude =
            format!("mkdir -p \"$HOME/.local/bin\" \"$HOME/.claude\" && cp '{got}/claude' \"$HOME/.local/bin/claude\"\n");
        self.write("web/claude.ai/install.sh", claude);
        let machine = if kind() == "arm64" { "arm64" } else { "amd64" };
        // jq: one file.
        let release = "web/github.com/jqlang/jq/releases/download/jq-1.8.2";
        let name = format!("jq-{}-{machine}", if is_a_mac() { "macos" } else { "linux" });
        self.write(format!("{release}/{name}"), self.text("got/jq"));
        self.write(format!("{release}/sha256sum.txt"), self.sum(release, &name));
        // gh: in a folder of its own, packed.
        let release = "web/github.com/cli/cli/releases/download/v2.108.0";
        let name = format!("gh_2.108.0_{}_{machine}", if is_a_mac() { "macOS" } else { "linux" });
        self.script(format!("pack/{name}/bin/gh"), &self.text("got/gh"));
        fs::create_dir_all(self.at(release)).unwrap();
        let packs = r#"cd "$1" && if [ "${3%.zip}" != "$3" ]; then zip -q -r "$3" "$2"; else tar -czf "$3" "$2"; fi"#;
        let packed = format!("{name}.{}", if is_a_mac() { "zip" } else { "tar.gz" });
        self.tells(["bash", "-c", packs, "_", &self.at("pack"), &name, &self.at(&format!("{release}/{packed}"))]);
        self.write(format!("{release}/gh_2.108.0_checksums.txt"), self.sum(release, &packed));
    }

    /// Its line in a list of checksums.
    fn sum(&self, folder: &str, name: &str) -> String {
        let sum = self.tells(["shasum", "-a", "256", &self.at(&format!("{folder}/{name}"))]);
        format!("{}  {name}\n", sum.split(' ').next().unwrap())
    }

    /// This checkout as what get.sh clones, released as 0.1.0, and one commit more on main. And its program.
    fn has_heel_at_github(&self) {
        let source = self.copies("source");
        for words in [
            "init -q",
            "symbolic-ref HEAD refs/heads/main",
            "add -A",
            "commit -q -m Heel",
            "tag v0.1.0",
            "commit -q --allow-empty -m more",
        ] {
            self.git("source", words);
        }
        self.set("HEEL_REPO", source);
        self.publishes(&root().to_string_lossy());
        self.write("panes/panes-newest/key", format!("{}\n", self.key()));
    }

    fn key(&self) -> &'static str {
        program().rsplit('-').next().unwrap()
    }

    /// Heel's latest release from now on.
    fn releases(&self, tag: &str) {
        self.git("source", ["tag", tag]);
        self.write("latest", format!("{tag}\n"));
    }

    /// That is Heel's newest program now, with the right checksum.
    fn publishes_as_newest(&self, file: &str) {
        let sum = self.tells(["shasum", "-a", "256", file]);
        self.puts_at_github(self.key(), file, sum.split(' ').next().unwrap());
    }

    /// The same of a script.
    fn publishes_script(&self, text: &str) {
        self.script("old", text);
        self.publishes_as_newest(&self.at("old"));
    }

    /// Git itself, past what notes who calls it.
    fn git(&self, folder: impl AsRef<Path>, words: impl Words) -> String {
        let (folder, words) = (self.t.join(folder).to_string_lossy().into_owned(), words.words());
        let words: Vec<&str> = [self.git.as_str(), "-C", &folder].into_iter().chain(words.iter().map(String::as_str)).collect();
        self.tells(&words[..])
    }

    /// This checkout, not as a clone.
    fn copies(&self, folder: &str) -> String {
        self.check.copies_by(&self.git, folder)
    }

    /// Heel, installed by hand there, from its main.
    fn clones_to(&self, folder: &str) -> String {
        let clone = self.at(folder);
        self.tells([&self.git, "clone", "-q", &self.at("source"), &clone]);
        self.tells(["GH_TELEMETRY=0", &format!("{clone}/install.sh"), "--main"]);
        clone
    }

    /// herdr with its hook and a config, and Heel's folder on the PATH: nothing is needed but Heel. And what herdr has of its plugin.
    fn was_used_before(&self) {
        self.copies("plugin");
        self.write(self.in_home(".claude/hooks/herdr"), "");
        self.write(self.in_home(".config/herdr/config.toml"), "onboarding = false\n");
        self.set("PATH", format!("{}:{}", self.in_home(".local/bin"), self.var("PATH")));
    }

    // --- What someone does ---

    /// As they type it, in a terminal.
    #[track_caller]
    fn piped(&self, status: i32, steps: &[&str], words: &str) {
        self.exits(status, &self.as_piped(steps, words).iter().map(String::as_str).collect::<Vec<_>>()[..]);
    }

    fn as_piped(&self, steps: &[&str], words: &str) -> Vec<String> {
        let pipes = r#"cat "$1" | bash -s -- "${@:2}""#;
        let get = here("get.sh");
        let first = [self.stand_in(), "terminal"].into_iter().chain(steps.iter().copied());
        first.chain(["--", "bash", "-c", pipes, "_", &get]).chain(words.split_whitespace()).map(str::to_owned).collect()
    }

    /// As in CI.
    #[track_caller]
    fn without_terminal(&self, status: i32, words: &str) {
        self.piped(status, &["--none"], words);
    }

    /// The get.sh in that folder.
    #[track_caller]
    fn in_folder(&self, status: i32, folder: &str, words: &str) {
        let get = format!("{folder}/get.sh");
        let words: Vec<&str> =
            [self.stand_in(), "terminal", "--none", "--", &get].into_iter().chain(words.split_whitespace()).collect();
        self.exits(status, &words[..]);
    }

    /// As `herdr plugin install` runs it, from a folder of herdr's, after its own question.
    #[track_caller]
    fn as_a_plugin(&self, status: i32, steps: &[&str]) {
        let words = [&[self.stand_in(), "terminal"], steps, &["--", "bash", "get.sh", "--plugin"]].concat();
        self.cd(self.at("plugin"));
        self.exits(status, &words[..]);
        self.cd(self.home());
    }

    /// It ends, and soon nothing temporary is left: a closed window doesn't wait for what ran in it.
    #[track_caller]
    fn is_cut_off(&self, steps: &[&str]) {
        let status = self.run(&self.as_piped(steps, "").iter().map(String::as_str).collect::<Vec<_>>()[..]);
        assert!(status != 124, "it went on");
        until("nothing temporary is left", || names(self.at("tmp")).is_empty());
    }

    // --- What came of it ---

    /// All that is in the home. What git keeps for itself can change by a look at it.
    fn now(&self) -> Snapshot {
        self.of_home().without_git()
    }

    #[track_caller]
    fn unchanged(&self, before: &Snapshot) {
        before.is(&self.now());
        self.has_nothing_temporary();
    }

    #[track_caller]
    fn has_nothing_temporary(&self) {
        let of_home = names(self.home()).into_iter().filter(|name| name.starts_with(".heel-get"));
        assert_eq!(names(self.at("tmp")).into_iter().chain(of_home).collect::<Vec<_>>(), [""; 0]);
    }

    /// What its heel says.
    fn version(&self) -> String {
        let path = format!("PATH={}:{}", self.in_home(".local/bin"), self.var("PATH"));
        self.tells([&path, "heel", "--version"])
    }

    /// A new window has Heel's folder on its PATH.
    fn in_a_new_window(&self) -> String {
        format!("PATH={}:{}", self.in_home(".local/bin"), self.var("PATH"))
    }

    #[track_caller]
    fn all_there(&self) {
        for tool in ["claude", "herdr", "gh", "git", "jq", "heel"] {
            let places = [self.in_home(&format!(".local/bin/{tool}")), self.at(&format!("bin/{tool}"))];
            assert!(places.iter().any(may_run), "no {tool}\noutput: {}", self.out());
        }
        assert_eq!(self.version(), "Heel 0.1.0");
        for skill in ["heel", "herdr"] {
            assert!(
                !self.text(self.in_home(&format!(".claude/skills/{skill}/SKILL.md"))).is_empty(),
                "the skill {skill} isn't linked"
            );
        }
        assert!(self.has_file(self.in_home(".claude/hooks/herdr")), "herdr's hook isn't there");
        assert_eq!(self.text(self.in_home(".config/herdr/config.toml")), "onboarding = false\n");
        self.has_nothing_temporary();
    }

    /// Another run has nothing to do, and does nothing.
    #[track_caller]
    fn again_nothing(&self) {
        let before = self.now();
        self.piped(0, NOTHING, "");
        self.has("Everything is there: ");
        self.lacks("Go ahead?");
        self.unchanged(&before);
    }

    /// Nothing of Heel is where it puts it.
    #[track_caller]
    fn has_no_heel(&self) {
        self.is_gone(self.in_home(".local/share/heel"));
    }

    /// In its folder for Heel nothing is, and nothing half either.
    #[track_caller]
    fn has_nothing_half(&self) {
        assert_eq!(names(self.in_home(".local/share")), [""; 0]);
    }

    /// Where the command in the home is from.
    fn linked(&self) -> String {
        link(self.in_home(".local/bin/heel"))
    }

    fn calls(&self, of: &str) -> Vec<String> {
        self.text("fake/calls").lines().filter(|line| line.starts_with(of)).map(str::to_owned).collect()
    }
}

// --- From nothing ---

#[test]
fn from_nothing_with_homebrew() {
    let m = machine(&["git"]);
    m.has_homebrew();
    m.piped(0, YES_TO_ALL, "");
    m.has_all(&["You have:  git", "get herdr, gh and jq, with Homebrew", "get Claude Code, with its own installer"]);
    m.has_all(&["put Heel 0.1.0 in ~/.local/share/heel", "with a line in ~/.zshrc", "add it to herdr as a plugin"]);
    m.has_all(&["No key. For one later: heel key --write", "✓", "~/.local/bin/heel init ~/code/website"]);
    m.lacks("command not found");
    m.all_there();
    m.called(&format!("herdr plugin link {}", m.in_home(".local/share/heel")));
    assert_eq!(m.text(m.in_home(".zshrc")).matches(r#"PATH="$HOME/.local/bin:$PATH""#).count(), 1);
    let mut got = m.calls("brew install");
    got.sort();
    assert_eq!(got, ["gh", "herdr", "jq"].map(|tool| format!("brew install --formula {tool}")));
    m.again_nothing();
    // In a new window, heel is on the PATH.
    m.set("PATH", format!("{}:{}", m.in_home(".local/bin"), m.var("PATH")));
    m.piped(0, NOTHING, "");
    m.has("    heel init ~/code/website");
}

#[test]
fn from_nothing_without_homebrew() {
    let m = machine(&["git"]);
    m.piped(0, YES_TO_ALL, "");
    m.has_all(&["get herdr, with its own installer from herdr.dev", "get gh and jq, as released on GitHub"]);
    m.all_there();
    for tool in ["gh", "jq", "herdr"] {
        assert!(may_run(&m.in_home(&format!(".local/bin/{tool}"))), "{tool} isn't in ~/.local/bin");
    }
    m.again_nothing();
}

#[test]
fn only_what_is_missing_is_got() {
    let m = machine(&["git", "jq", "herdr", "claude"]);
    m.has_homebrew();
    m.piped(0, YES_TO_ALL, "");
    m.has_all(&["You have:  Claude Code, herdr, git and jq", "get gh, with Homebrew"]);
    m.all_there();
    assert_eq!(m.calls("brew install").len(), 1);
}

/// `heel init` has them log in, but not everyone begins with that.
#[test]
fn a_gh_without_a_login_is_said_so() {
    let m = machine(&["git", "jq", "herdr", "claude"]);
    m.write("fake/logged-out", "");
    m.piped(0, YES_TO_ALL, "");
    // Its folder isn't on the PATH of this window yet.
    m.has("gh isn't logged in yet, and pull requests and CI go through it. To log in: ~/.local/bin/gh auth login");
    let before = m.now();
    m.piped(0, NOTHING, "");
    m.has_all(&["Everything is there", "gh isn't logged in yet"]);
    m.unchanged(&before);
    // On the PATH its name alone does.
    m.set("PATH", format!("{}:{}", m.in_home(".local/bin"), m.var("PATH")));
    m.piped(0, NOTHING, "");
    m.has("To log in: gh auth login");
    fs::remove_file(m.at("fake/logged-out")).unwrap();
    // Only GitHub could say whether it takes the login. That isn't asked, as it can take long without a network.
    m.write("fake/offline", "");
    m.piped(0, NOTHING, "");
    m.has("Everything is there");
    m.lacks("logged in");
}

#[test]
fn main_instead_of_the_release() {
    let m = machine(TOOLS);
    m.piped(0, YES_TO_ALL, "--main");
    m.has("put Heel from main in");
    assert_eq!(m.git(m.in_home(".local/share/heel"), "symbolic-ref --short HEAD"), "main");
}

// --- The question ---

/// As after a `git pull`: the look says that it would link it in, and leaves the download to after the yes.
#[test]
fn a_look_gets_no_program() {
    let m = machine(&["git"]);
    m.piped(0, YES_TO_ALL, "");
    let bin = m.in_home(".local/share/heel/dashboard/bin");
    fs::remove_dir_all(&bin).unwrap();
    let before = m.now();
    m.piped(0, NOTHING, "--dry-run");
    m.has_all(&["link Heel 0.1.0 in, from ~/.local/share/heel", "Only a look"]);
    m.unchanged(&before);
    m.piped(1, NO, "");
    m.has("Nothing was changed.");
    m.unchanged(&before);
    m.is_gone(&bin);
    m.piped(0, YES, "");
    m.all_there();
}

#[test]
fn no_changes_nothing() {
    let m = machine(&["git"]);
    let before = m.now();
    // The next command, pasted along with this one, is no yes. Nor is the end of the input, or Ctrl-C.
    for (status, steps, says) in [
        (1, NO, "Nothing was changed."),
        (1, &["Go ahead?", r"heel init ~/code/website\r", "y or n", r"no\r"], "Please type y or n"),
        (1, &["Go ahead?", r"\x04"], "Nothing was changed."),
        (130, &["Go ahead?", r"\x03"], "Nothing was changed."),
    ] {
        m.piped(status, steps, "");
        m.has(says);
        m.unchanged(&before);
    }
    m.piped(0, NOTHING, "--dry-run");
    m.has("Only a look");
    m.unchanged(&before);
    m.piped(2, NOTHING, "--nonsense");
    m.unchanged(&before);
}

/// As an impatient Enter while it still looks, or an empty line pasted along with the command.
#[test]
fn what_was_typed_before_the_question_is_no_answer() {
    let m = machine(&["git"]);
    m.write("fake/slow", "");
    let before = m.now();
    m.piped(1, &["looking at", r"\r\ry\r", "Go ahead?", r"n\r"], "");
    m.has("Nothing was changed.");
    m.unchanged(&before);
}

#[test]
fn without_a_terminal_it_needs_yes() {
    let m = machine(&["git"]);
    let before = m.now();
    m.without_terminal(1, "");
    m.has_all(&["There is no terminal to ask you in, so nothing was changed", "--yes"]);
    m.unchanged(&before);
    m.without_terminal(0, "--yes");
    m.lacks("\r");
    m.all_there();
}

/// Its list goes into the file. They still see it before they're asked.
#[test]
fn with_its_output_in_a_file_the_list_is_shown() {
    let m = machine(TOOLS);
    let steps = [&["put Heel 0.1.0 in", ""], NO].concat();
    let to_a_file = ["--", "bash", "-c", r#"cat "$1" | bash >"$2""#, "_", &here("get.sh"), &m.at("log")];
    m.exits(1, &[&[m.stand_in(), "terminal"], &steps[..], &to_a_file].concat()[..]);
}

// --- What it gets ---

#[test]
fn without_a_network_nothing_changes() {
    let m = machine(&["git"]);
    m.write("fake/offline", "");
    let before = m.now();
    m.piped(1, NOTHING, "");
    m.has("Can't reach GitHub, so nothing was changed");
    m.unchanged(&before);
    // With everything there, it needs none.
    fs::remove_file(m.at("fake/offline")).unwrap();
    m.piped(0, YES_TO_ALL, "");
    m.write("fake/offline", "");
    m.again_nothing();
}

/// What a broken connection leaves of the script: each of these is its first part.
#[test]
fn a_download_that_breaks_off_runs_nothing() {
    let m = machine(&["git"]);
    let before = m.now();
    let get = fs::read_to_string(here("get.sh")).unwrap();
    let after_lines = (1..get.lines().count()).step_by(9).map(|n| get.split_inclusive('\n').take(n).collect::<String>());
    let after_bytes = [2, 3, 5, 8, 11, 14, 15, 16, 17, 18, 30].map(|n| get[..get.len() - n].to_owned());
    for part in after_lines.chain(after_bytes) {
        m.write("part", &part);
        m.run([m.stand_in(), "terminal", "--none", "--", "bash", "-c", r#"cat "$1" | bash -s -- --yes"#, "_", &m.at("part")]);
        m.run(["bash", &m.at("part"), "--yes"]);
    }
    m.unchanged(&before);
    assert_eq!(m.text("fake/calls"), "", "it ran something");
}

#[test]
fn a_wrong_checksum_is_not_installed() {
    let m = machine(&["git"]);
    let release = "web/github.com/cli/cli/releases/download/v2.108.0";
    let packed = names(m.at(release)).into_iter().find(|name| !name.ends_with(".txt")).unwrap();
    m.adds(&format!("{release}/{packed}"), "changed on the way");
    m.piped(1, YES, "");
    m.has_all(&["gh didn't work", "is wrong, so it wasn't installed", "it goes on from there"]);
    let left: Vec<String> = names(m.in_home(".local/bin")).into_iter().filter(|name| name.contains("gh")).collect();
    assert_eq!(left, [""; 0]);
}

/// What get.sh runs is what CI has published, and all of it.
#[test]
fn only_a_whole_program_that_knows_the_word_is_run() {
    let m = machine(TOOLS);
    let before = m.now();
    let (old_ran, ran) = (m.at("fake/old-ran"), m.at("fake/ran"));
    m.publishes_script(&format!("#!/bin/sh\necho \"$*\" >>'{old_ran}'\necho 'usage: heel' >&2; exit 1\n"));
    m.without_terminal(1, "--yes");
    m.has("Heel's installer is being renewed right now, so nothing was changed");
    m.lacks("usage: heel");
    m.unchanged(&before);
    assert_eq!(m.text(&old_ran), "get\n");
    m.script("old", &format!("#!/bin/sh\n: >'{ran}'\n"));
    let its = format!("panes/panes-{}", m.key());
    m.adds(&format!("{its}/heel-{}-{}", if is_a_mac() { "macos" } else { "linux" }, kind()), "echo half");
    m.without_terminal(1, "--yes");
    m.has("What came from GitHub is broken, so nothing was changed");
    m.unchanged(&before);
    assert_eq!(m.text(&old_ran), "get\n");
    m.publishes_as_newest(&m.at("old"));
    m.write(format!("{its}/SHA256SUMS"), "");
    m.without_terminal(1, "--yes");
    m.has("is broken");
    assert!(!m.has_file(ran), "it ran without a checksum");
    // The pointer to it is gone for a moment while CI puts a new one there.
    m.publishes_as_newest(program());
    m.write("fake/pointer-moves", "");
    m.without_terminal(0, "--yes");
    m.has("linked in");
}

#[test]
fn what_is_published_wrong_is_said_so() {
    let m = machine(TOOLS);
    let before = m.now();
    let fails = |says: &str, lacks: &str| {
        m.without_terminal(1, "--yes");
        m.has(says);
        m.lacks(lacks);
        m.unchanged(&before);
    };
    // One that the system ends, as a Mac does with what it doesn't trust.
    m.publishes_script("#!/bin/sh\nkill -9 $$\n");
    fails("Heel's program doesn't run on this system, so nothing was changed", "renewed");
    // Nothing, or a page to log in to this network.
    let key = "panes/panes-newest/key";
    m.write(key, "");
    fails("Can't reach GitHub", "renewed");
    m.write(key, "<html>Welcome to our hotel</html>\n");
    fails("Can't reach GitHub", "renewed");
    fs::remove_file(m.at(key)).unwrap();
    fails("Heel's installer is being renewed right now", "Can't reach");
    // As by a proxy. That one doesn't go away in ten minutes.
    m.write("fake/refuses", "403");
    fails("as the server answered with the error 403", "renewed");
    fs::remove_file(m.at("fake/refuses")).unwrap();
    m.write("fake/disk-full", "");
    fails(&format!("can't be put into {}", m.at("tmp")), "online");
    m.has("Is there room on the disk?");
}

/// As where /tmp is mounted so: a stand-in for chmod that lets no file there run.
#[test]
fn where_nothing_runs_in_the_temporary_folder_it_goes_on() {
    let m = machine(TOOLS);
    let chmod = link(m.at("bin/chmod"));
    let only_at_home =
        format!("#!/bin/sh\ncase $2 in '{}'/*) exec '{chmod}' \"$@\" ;; esac\n", m.in_home("").trim_end_matches('/'));
    m.tool("chmod", &only_at_home);
    let before = m.now();
    m.without_terminal(0, "--dry-run");
    m.has("Only a look: nothing was changed");
    m.unchanged(&before);
    m.tool("chmod", "#!/bin/sh\n");
    m.without_terminal(1, "--yes");
    m.has("Heel's program doesn't run on this system, so nothing was changed");
    m.unchanged(&before);
    m.tool("chmod", &only_at_home);
    if !m.is_root() {
        may(0o500, m.home());
        m.without_terminal(1, "--yes");
        may(0o700, m.home());
        m.has("runs in none of the folders for it");
        m.unchanged(&before);
    }
    m.without_terminal(0, "--yes");
    m.all_there();
}

#[test]
fn a_folder_for_temporary_files_without_its_whole_path_is_emptied_too() {
    let m = machine(TOOLS);
    fs::create_dir(m.in_home("tmp")).unwrap();
    m.set("TMPDIR", "tmp");
    m.without_terminal(0, "--dry-run");
    m.has("Only a look");
    assert_eq!(names(m.in_home("tmp")), [""; 0]);
}

// --- Stopped on the way ---

#[test]
fn it_goes_on_where_it_was_stopped() {
    let m = machine(&["git"]);
    m.has_homebrew();
    m.write("fake/brew-fails-gh", "");
    m.piped(1, YES, "");
    m.has_all(&["Error: no bottle for gh", "By hand instead: "]);
    m.has_no_heel();
    fs::remove_file(m.at("fake/brew-fails-gh")).unwrap();
    m.write("fake/calls", "");
    m.piped(0, YES_TO_ALL, "");
    m.has("get gh and jq, with Homebrew");
    m.lacks("get Claude Code");
    m.not_called("brew install --formula herdr");
    m.all_there();
    m.again_nothing();
}

/// As with Ctrl-C while it clones: nothing half is in its place.
#[test]
fn stopped_while_cloning_nothing_half_is_left() {
    let m = machine(TOOLS);
    m.tool("git", &m.git_that("case \"$1\" in clone) sleep 30 ;; esac"));
    m.piped(130, &[YES, &[" Heel ·", r"\x03"]].concat(), "");
    m.has("Stopped. Run the same command again");
    m.has_nothing_half();
    m.puts("git", "bin");
    m.piped(0, YES_TO_ALL, "");
    m.all_there();
    m.again_nothing();
    // Killed between the clone and the links: that clone is used.
    fs::rename(m.in_home(".local/bin/heel"), m.at("old-heel")).unwrap();
    fs::rename(m.in_home(".claude/skills"), m.at("old-skills")).unwrap();
    m.write("fake/calls", "");
    m.piped(0, YES, "");
    m.has("link Heel 0.1.0 in");
    m.not_called("git clone");
    m.all_there();
}

/// And not before, as another run may still be at it. One that is in use has a name like that, if it was whole and somebody installed it.
#[test]
fn what_a_killed_clone_left_goes_a_day_later() {
    let m = machine(TOOLS);
    let share = m.in_home(".local/share");
    let (long_ago, in_use) = ("202001010000", m.clones_to(&m.in_home(".local/share/heel.new.12-0")));
    m.write(format!("{in_use}/notes.txt"), "mine\n");
    m.passes(["touch", "-t", long_ago, &in_use]);
    m.piped(0, YES_TO_ALL, "");
    m.has("~/.local/share/heel.new.12-0)");
    // What is left of git, if that is killed while it waits for GitHub.
    let killed = |name: &str| {
        let folder = format!("{share}/{name}");
        let clone = m.starts([&m.git, "clone", "-q", "-u", "sleep 3; false", &m.at("source"), &folder]);
        until("it has begun", || m.has_file(format!("{folder}/.git/refs")));
        clone.gets("KILL");
        assert_ne!(clone.ends(), 0);
        assert_eq!(names(&folder), [".git"]);
        folder
    };
    let old = killed("heel.new.12-1");
    killed("heel.new.12-2");
    m.passes(["touch", "-t", long_ago, &old]);
    let before = m.now();
    m.piped(0, NOTHING, "--dry-run");
    m.has("Everything is there");
    m.unchanged(&before);
    m.piped(0, NOTHING, "");
    m.has("Everything is there");
    assert_eq!(names(&share), ["heel.new.12-0", "heel.new.12-2"]);
    assert_eq!(m.text(format!("{in_use}/notes.txt")), "mine\n");
    assert!(m.version().starts_with("Heel "));
}

#[test]
fn stopped_while_it_looks_it_says_only_that() {
    let m = machine(TOOLS);
    let before = m.now();
    m.write("fake/slow", "/herdr-heel/releases/latest\n");
    m.piped(130, &["looking at", r"\x03"], "");
    m.has("Stopped. Nothing was changed.");
    m.lacks("Can't reach");
    m.lacks("Go ahead?");
    m.unchanged(&before);
    fs::remove_file(m.at("fake/slow")).unwrap();
    m.piped(0, YES_TO_ALL, "");
    // And it asks nothing after that, as Enter would be a yes to it.
    let before = m.now();
    m.write("fake/slow", "/herdr-heel/releases/latest\n");
    m.piped(130, &["looking for a newer version", r"\x03"], "");
    m.has("Stopped. Nothing was changed.");
    m.lacks("A key for it");
    m.unchanged(&before);
}

/// By Ctrl-\ too. And with its window closed, where nobody can be told any more.
#[test]
fn stopped_in_any_way_it_leaves_nothing_temporary() {
    let m = machine(TOOLS);
    let before = m.now();
    m.write("fake/slow", "/panes-newest/key\n");
    m.is_cut_off(&["getting Heel's installer", r"\x1c"]);
    m.unchanged(&before);
    m.is_cut_off(&["getting Heel's installer", "close"]);
    m.unchanged(&before);
    m.write("fake/slow", "/herdr-heel/releases/latest\n");
    m.is_cut_off(&["looking at", "close"]);
    m.unchanged(&before);
    // For longer than this waits for what has to be gone.
    m.tool("git", &m.git_that("case \"$1\" in clone) sleep 100 ;; esac"));
    m.is_cut_off(&[YES, &[" Heel ·", "close"]].concat());
    until("nothing half is left", || names(m.in_home(".local/share")).is_empty());
}

#[test]
fn stopped_while_it_updates_it_asks_nothing_more() {
    let m = machine(TOOLS);
    m.was_used_before();
    m.as_a_plugin(0, NO_KEY);
    m.releases("v0.2.0");
    let config = m.text(m.var("HERDR_CONFIG_PATH"));
    m.tool("git", &m.git_that("case \"$*\" in *fetch*) sleep 30 ;; esac"));
    m.as_a_plugin(130, &["Update it? [Y/n]", r"\r", " Heel 0.2.0 ·", r"\x03"]);
    m.has("Stopped. Run the same command again");
    m.lacks("A key for it");
    m.lacks("The update didn't work");
    assert_eq!(m.text(m.var("HERDR_CONFIG_PATH")), config);
    m.has_nothing_temporary();
}

/// In another window, or as the whole session ends: not only what runs at that moment ends, but get.sh too.
#[test]
fn killed_it_ends_with_all_it_started() {
    let m = machine(TOOLS);
    let clones = m.at("clones");
    m.tool("git", &m.git_that(&format!("case \"$1\" in clone) echo $$ >'{clones}'; exec sleep 30 ;; esac")));
    for signal in ["TERM", "HUP"] {
        // In a group of its own, where HUP isn't ignored, as for a command in the background.
        let alone = r#"$SIG{HUP} = $SIG{INT} = "DEFAULT"; setpgrp; exec "bash", @ARGV"#;
        let run = m.starts(["perl", "-e", alone, &here("get.sh"), "--yes"]);
        until("it clones", || !m.text(&clones).is_empty());
        run.gets(signal);
        assert_eq!(run.ends(), 130, "{}", m.out());
        m.has("Stopped. Run the same command again");
        assert!(m.run(["kill", "-0", m.text(&clones).trim_end()]) != 0, "the clone goes on after {signal}");
        m.has_nothing_half();
        m.has_nothing_temporary();
        fs::remove_file(&clones).unwrap();
    }
}

// --- With a Heel that is there ---

#[test]
fn an_install_that_is_there_stays_as_it_is() {
    let m = machine(&["git", "jq", "herdr", "claude"]);
    m.has_homebrew();
    let mine = m.clones_to("mine/heel");
    m.piped(0, YES_TO_ALL, "");
    m.has_all(&["Heel 0.1.0 and 1 commit since", &format!("({mine})"), "add it to herdr as a plugin"]);
    m.lacks("put Heel");
    m.lacks("link ");
    m.has_no_heel();
    assert_eq!(m.linked(), format!("{mine}/bin/heel"));
    assert_eq!(m.git(&mine, "symbolic-ref --short HEAD"), "main");
    m.again_nothing();
}

/// As in a throwaway home, with the heel of the real one on the PATH. That clone has an install.sh from before it left a clone in use alone:
/// it would move this one to the release.
#[test]
fn one_in_use_from_another_home_keeps_its_version() {
    let m = machine(TOOLS);
    // An older install.sh goes to the latest release each time, unless it's told not to.
    let goes = r#"[[ " $* " == *" --main "* || " $* " == *" --dry-run "* ]] || git -C "$here" checkout --quiet --detach v0.1.0"#;
    let install = m.text("source/install.sh");
    assert_eq!(install.lines().filter(|line| line.starts_with("here=")).count(), 1, "this no longer makes an older one");
    let older = |line: &str| format!("{line}\n{}", if line.starts_with("here=") { format!("{goes}\n") } else { String::new() });
    m.write("source/install.sh", install.lines().map(older).collect::<String>());
    m.git("source", "commit -q -a -m older");
    let mine = m.clones_to("mine/heel");
    let first = m.in_home(".local/bin");
    let stands = || format!("{} {}", m.git(&mine, "symbolic-ref --short HEAD"), m.git(&mine, "rev-parse HEAD"));
    let was = stands();
    assert!(was.starts_with("main "), "{was}");
    m.has_a_new_home("second");
    m.set("HERDR_CONFIG_PATH", m.in_home(".config/herdr/config.toml"));
    m.cd(m.home());
    let path = m.var("PATH");
    m.set("PATH", format!("{first}:{path}"));
    m.without_terminal(0, "--yes");
    m.set("PATH", path);
    m.has_all(&["link Heel 0.1.0 and 2 commits since (", &format!("in, from {mine}")]);
    assert_eq!(stands(), was);
    assert_eq!(m.linked(), format!("{mine}/bin/heel"));
    m.piped(0, NO_KEY, "");
    m.again_nothing();
}

/// Only 0.4.0 can bring that over, so what it installs goes there first. That one is a stand-in here.
#[test]
fn one_from_before_0_4_0_is_said_to_need_an_update() {
    let m = machine(TOOLS);
    let then = m.at("then");
    m.tells([&m.git, "clone", "-q", &m.at("source"), &then]);
    // It has no program, and doesn't look for an install from before it: it brings that over.
    m.script("then/install.sh", OF_0_4_0);
    m.git(&then, "commit -q -a -m 'Heel 0.4.0'");
    m.git("source", ["fetch", "-q", &then, "HEAD:refs/tags/v0.4.0"]);
    links(m.at("co-herdr/roles/coordinator.md"), m.in_home(".claude/co-herdr/coordinator.md"));
    m.piped(0, YES_TO_ALL, "");
    m.has_all(&["version  v0.4.0 for now", "then run: heel update", "note     0.4.0 was here"]);
    m.lacks("command not found");
    assert_eq!(m.git(m.in_home(".local/share/heel"), "describe --tags --exact-match"), "v0.4.0");
}

#[test]
fn something_else_in_its_place_is_left_alone() {
    let m = machine(TOOLS);
    m.write(m.in_home(".local/share/heel/notes"), "mine\n");
    let before = m.now();
    m.piped(1, NOTHING, "");
    m.has("~/.local/share/heel is where Heel goes, but something else is there");
    m.unchanged(&before);
}

#[test]
fn a_newer_version_is_mentioned() {
    let m = machine(TOOLS);
    m.piped(0, YES_TO_ALL, "");
    m.releases("v0.2.0");
    let before = m.now();
    m.without_terminal(0, "");
    m.has("Heel 0.1.0 is here, in ~/.local/share/heel, and 0.2.0 is out. To update it: heel update");
    m.unchanged(&before);
    m.piped(0, NOTHING, "--yes");
    m.has("0.2.0 is out. To update it");
    m.unchanged(&before);
    m.piped(0, NOTHING, "");
    m.has_all(&["0.2.0 is out. To update it", "heel init"]);
    m.lacks("Update it?");
}

// --- Odd computers ---

#[test]
fn git_that_only_the_system_can_install_is_named() {
    let m = machine(&["jq"]);
    m.is_a("Linux", "x86_64");
    m.tool("apt-get", "#!/bin/sh\n");
    let before = m.now();
    m.piped(1, NOTHING, "");
    m.has_all(&["git is missing, and only your system can install it", "sudo apt-get install -y git"]);
    m.unchanged(&before);
    // From a folder with Heel in it too, whose program can't be known without git.
    m.in_folder(1, &m.copies("plugins/heel"), "--here --yes");
    m.has("git is missing");
    m.lacks("command not found");
    m.unchanged(&before);
}

#[test]
fn git_on_a_mac_comes_from_apple() {
    let m = machine(&["jq", "herdr", "gh", "claude"]);
    m.is_a("Darwin", "arm64");
    m.tool("xcode-select", &APPLE.replace("$FAKE", &m.at("fake")).replace("$T", m.t.to_str().unwrap()));
    // Its window needs someone in front of this Mac.
    let before = m.now();
    m.set("SSH_CONNECTION", "1.2.3.4 5 6.7.8.9 22");
    m.piped(1, NOTHING, "");
    m.unset("SSH_CONNECTION");
    m.has("xcode-select --install   # at the Mac's own screen");
    m.without_terminal(1, "--yes");
    m.has("at the Mac's own screen");
    m.unchanged(&before);
    m.not_called("xcode-select --install");
    m.piped(0, YES_TO_ALL, "");
    m.has_all(&["get git, with Apple's own installer", "Apple asks in a window of its own"]);
    m.called("xcode-select --install");
    m.all_there();
}

/// The git that a Mac has without Apple's tools only opens their window. So the one that looks for this folder's program isn't asked.
#[test]
fn without_apples_tools_its_git_is_never_asked() {
    let m = machine(&["jq"]);
    let folder = m.copies("plugins/heel");
    m.is_a("Darwin", "arm64");
    m.tool("xcode-select", "#!/bin/sh\nexit 2\n");
    m.set("PATH", format!("{}:/usr/bin", m.at("bin")));
    m.run([m.stand_in(), "terminal", "--none", "--", &format!("{folder}/get.sh"), "--here", "--dry-run"]);
    m.called("panes-newest/key");
}

#[test]
fn with_sudo_it_stops() {
    let m = machine(&["git"]);
    m.tool("id", "#!/bin/sh\necho 0\n");
    let before = m.now();
    m.set("SUDO_USER", "you");
    m.piped(1, NOTHING, "");
    m.has("without sudo");
    m.unchanged(&before);
}

#[test]
fn a_home_outside_the_tests_is_refused() {
    let m = machine(&["git"]);
    fs::create_dir(m.at("other")).unwrap();
    m.set("HEEL_ONLY_IN", m.at("other"));
    m.piped(1, NOTHING, "");
    m.has("so nothing was read or written");
}

#[test]
fn piped_into_another_shell_it_says_so() {
    let c = Check::new();
    for shell in ["dash", "busybox sh"] {
        let its = shell.split(' ').next().unwrap();
        if c.run(["bash", "-c", "type -P \"$1\"", "_", its]) == 0 {
            c.exits(1, ["bash", "-c", &format!("{shell} <\"$1\""), "_", &here("get.sh")]);
            c.has("Pipe it into bash");
        }
    }
}

#[test]
fn without_a_home_it_stops() {
    let m = machine(TOOLS);
    let before = m.now();
    m.exits(1, ["env", "-u", "HOME", "bash", &here("get.sh"), "--yes"]);
    m.has("HOME isn't set to a folder");
    m.unchanged(&before);
    assert_eq!(m.text("fake/calls"), "", "it ran something");
    m.exits(1, [&format!("HOME={}", m.at("none")), "bash", &here("get.sh"), "--yes"]);
    m.has("HOME isn't set to a folder");
    m.unchanged(&before);
}

#[test]
fn an_old_herdr_is_said_so() {
    let m = machine(&["git", "jq", "gh", "claude"]);
    m.tool("herdr", "#!/bin/sh\n[ \"$1\" = --version ] && echo \"herdr 0.1.0\" || exit 2\n");
    m.piped(0, YES, "");
    m.has_all(&["this herdr can't print it", "It may be older than Heel needs", "heel init"]);
    m.is_gone(m.in_home(".claude/skills/herdr/SKILL.md"));
    m.lacks("A key for it");
    m.lacks("as a plugin");
    m.puts("herdr", "bin");
    m.piped(0, YES_TO_ALL, "");
    m.all_there();
    m.again_nothing();
}

#[test]
fn what_cant_work_is_said_first() {
    let m = machine(TOOLS);
    let before = m.now();
    m.set("CLAUDE_CONFIG_DIR", m.in_home("elsewhere"));
    m.piped(1, NOTHING, "");
    m.has("Heel only works with ~/.claude");
    m.unchanged(&before);
    m.set("CLAUDE_CONFIG_DIR", m.in_home(".claude/"));
    m.piped(0, NOTHING, "--dry-run");
    m.unchanged(&before);
    m.unset("CLAUDE_CONFIG_DIR");
    m.has_no("curl");
    m.piped(1, NOTHING, "");
    m.has("curl is missing");
    m.unchanged(&before);
}

// --- The user's own files ---

#[test]
fn each_shell_gets_the_line_in_its_own_file() {
    let m = machine(TOOLS);
    let goes_to = |shell: &str, system: &str, file: &str| {
        m.set("SHELL", format!("/usr/bin/{shell}"));
        m.is_a(system, kind());
        m.piped(0, NOTHING, "--dry-run");
        m.has(&format!("with a line in ~/{file}"));
    };
    goes_to("zsh", "Darwin", ".zshrc");
    goes_to("bash", "Linux", ".bashrc");
    goes_to("bash", "Darwin", ".bash_profile");
    // A new .bash_profile would hide this one.
    m.write(m.in_home(".profile"), "");
    goes_to("bash", "Darwin", ".profile");
    goes_to("fish", "Linux", ".config/fish/conf.d/heel.fish");
    m.set("SHELL", "/bin/tcsh");
    m.piped(0, NOTHING, "--dry-run");
    m.lacks("on your PATH, with");
    m.has("the PATH of your shell, tcsh");
}

/// In a container nobody has set SHELL. Then it's the one that the system has for this user.
#[test]
fn without_a_shell_in_the_environment_it_finds_it() {
    let m = machine(TOOLS);
    m.unset("SHELL");
    m.piped(0, NOTHING, "--dry-run");
    m.lacks("your shell, .");
    let shell = m.tells(["perl", "-e", "print((getpwuid($<))[8])"]);
    if shell.ends_with("/zsh") || shell.ends_with("/bash") {
        m.has("on your PATH, with a line in ~/.");
    }
}

#[test]
fn what_is_in_no_encoding_stays_as_it_is() {
    let m = machine(TOOLS);
    let odd: &[u8] = b"# caf\xe9\n";
    m.write(m.in_home(".zshrc"), odd);
    let passes = |words: &[String]| {
        let in_path = r#"export PATH="$PATH:/caf"$'\xe9'; exec "$@""#;
        let words: Vec<&str> = ["bash", "-c", in_path, "_"].into_iter().chain(words.iter().map(String::as_str)).collect();
        m.passes(&words[..]);
    };
    passes(&m.as_piped(YES_TO_ALL, ""));
    m.all_there();
    assert!(fs::read(m.in_home(".zshrc")).unwrap().starts_with(odd));
    let before = m.now();
    passes(&m.as_piped(NOTHING, ""));
    m.has("Everything is there: ");
    m.unchanged(&before);
}

#[test]
fn the_line_is_added_once_and_to_the_file_itself() {
    let m = machine(TOOLS);
    let file = m.at("dotfiles/zshrc");
    m.write(&file, "alias ll=\"ls -l\"");
    links(&file, m.in_home(".zshrc"));
    m.piped(0, YES_TO_ALL, "");
    assert_eq!(link(m.in_home(".zshrc")), file, "the link to the dotfiles is gone");
    let with_line = "alias ll=\"ls -l\"\n\n# Where Heel puts heel\nexport PATH=\"$HOME/.local/bin:$PATH\"\n";
    assert_eq!(m.text(file), with_line);
    m.again_nothing();
}

#[test]
fn herdrs_own_config_is_left_alone() {
    let m = machine(&["git", "jq", "gh", "claude"]);
    m.has_homebrew();
    m.write(m.in_home(".config/herdr/config.toml"), "[theme]\n");
    m.piped(0, YES_TO_ALL, "");
    m.lacks("welcome screen");
    assert_eq!(m.text(m.in_home(".config/herdr/config.toml")), "[theme]\n");
}

#[test]
fn files_that_were_moved_out_of_the_way_are_named() {
    let m = machine(TOOLS);
    let heel = m.in_home(".local/bin/heel");
    m.write(&heel, "mine\n");
    m.piped(0, YES_TO_ALL, "");
    m.has(&format!("kept     {heel}.before-heel"));
    m.all_there();
}

#[test]
fn in_a_project_it_names_that_one() {
    let m = machine(TOOLS);
    fs::create_dir(m.in_home("code")).unwrap();
    for name in ["code/shop", "code/my shop"] {
        m.tells(["cp", "-R", &m.repo.to_string_lossy(), &m.in_home(name)]);
    }
    m.cd(m.in_home("code/shop"));
    m.piped(0, YES_TO_ALL, "");
    m.has_all(&["for the project in this folder", "heel init ~/code/shop"]);
    m.cd(m.in_home("code/my shop"));
    m.piped(0, NOTHING, "");
    m.has(&format!("heel init {}", m.in_home("code/my\\ shop")));
}

/// Such as one that Nix made.
#[test]
fn a_shell_file_that_cant_be_written_ends_well() {
    let m = machine(TOOLS);
    if m.is_root() {
        return;
    }
    m.write(m.in_home(".zshrc"), "alias ll=\"ls -l\"\n");
    may(0o444, m.in_home(".zshrc"));
    m.piped(0, YES_TO_ALL, "");
    m.lacks("on your PATH, with");
    m.has_all(&["as ~/.zshrc can't be written: export PATH=", "heel init"]);
    m.again_nothing();
    // Nor if there is none, in a folder that can't be written to.
    fs::create_dir(m.at("zsh")).unwrap();
    may(0o555, m.at("zsh"));
    m.set("ZDOTDIR", m.at("zsh"));
    m.piped(0, NOTHING, "--dry-run");
    m.has_all(&["Everything is there", "/zsh/.zshrc can't be written: export PATH="]);
}

#[test]
fn a_home_with_a_space_and_git_settings_of_ones_own() {
    let m = machine_in("my machine", &["git"]);
    // The first three are those of every check.
    for (name, value) in [("COUNT", "4"), ("KEY_3", "clone.defaultRemoteName"), ("VALUE_3", "upstream")] {
        m.set(&format!("GIT_CONFIG_{name}"), value);
    }
    m.piped(0, YES_TO_ALL, "");
    m.set("GIT_CONFIG_COUNT", "3");
    m.all_there();
    m.again_nothing();
}

// --- The key, and the plugin ---

#[test]
fn with_a_yes_there_is_a_key() {
    let m = machine(TOOLS);
    m.piped(0, &[YES, &["A key for it, in herdr? ctrl+b, then shift+c", r"\r"]].concat(), "");
    let config = m.text(m.in_home(".config/herdr/config.toml"));
    assert_eq!(config.lines().filter(|line| *line == r#"command = "heel.open""#).count(), 1, "{config}");
    // Only a look never asks, not even with nothing left to do.
    m.tells([&m.in_a_new_window(), "heel", "key", "--remove"]);
    m.piped(0, NOTHING, "--dry-run");
    m.lacks("A key for it");
    m.tells([&m.in_a_new_window(), "heel", "key", "--write"]);
    m.called("herdr --session default server reload-config");
    m.again_nothing();
}

#[test]
fn as_a_plugin_it_only_asks_about_the_key() {
    let m = machine(TOOLS);
    m.was_used_before();
    m.as_a_plugin(0, &["A key for it", r"y\r"]);
    m.lacks("Go ahead?");
    m.has_all(&["Ready. In herdr, go to a pane in your project", "    press ctrl+b, then shift+c"]);
    assert_eq!(m.linked(), m.in_home(".local/share/heel/bin/heel"));
    // herdr adds it itself.
    m.not_called("plugin link");
    m.lacks("add it to herdr");
    // The user's own key is the one it names.
    let config = m.in_home(".config/herdr/config.toml");
    let other = |line: &str| if line.starts_with("key = ") { "key = \"prefix+o\"\n".to_owned() } else { format!("{line}\n") };
    m.write(&config, m.text(&config).lines().map(other).collect::<String>());
    m.as_a_plugin(0, NOTHING);
    m.has("    press ctrl+b, then o");
}

#[test]
fn as_a_plugin_it_updates_nothing_without_a_yes() {
    let m = machine(TOOLS);
    m.was_used_before();
    m.as_a_plugin(0, NO_KEY);
    let there = m.in_home(".local/share/heel");
    // The latest one already: then there is nothing to ask.
    m.as_a_plugin(0, NOTHING);
    m.lacks("Update it?");
    m.releases("v0.2.0");
    m.as_a_plugin(0, &["Update it? [Y/n]", r"n\r"]);
    m.has("Heel 0.1.0 is here already, in ~/.local/share/heel, and 0.2.0 is out");
    m.has("It stays at its version. To update it later: heel update");
    assert_eq!(m.version(), "Heel 0.1.0");
    m.as_a_plugin(0, &["--none"]);
    assert_eq!(m.version(), "Heel 0.1.0");
    // Git ends well if it can't replace a file, and says so.
    let warns = "case \"$*\" in *checkout*) echo \"warning: unable to unlink 'docs/a.md'\" >&2 ;; esac";
    m.tool("git", &m.git_that(warns));
    m.as_a_plugin(0, &["Update it? [Y/n]", r"\r"]);
    m.has_all(&["Heel 0.2.0", "warning: unable to unlink 'docs/a.md'", "Ready."]);
    assert_eq!(m.version(), "Heel 0.2.0");
    // Nor one with something of the user's in it, or on main.
    m.releases("v0.3.0");
    m.write(format!("{there}/get.sh"), "mine\n");
    m.as_a_plugin(0, NOTHING);
    m.lacks("Update it?");
    assert_eq!(m.text(format!("{there}/get.sh")), "mine\n");
    m.git(&there, "checkout -q -f main");
    m.as_a_plugin(0, NOTHING);
    m.lacks("Update it?");
}

#[test]
fn as_a_plugin_it_asks_before_it_gets_a_tool() {
    let m = machine(&["git", "jq", "herdr", "claude"]);
    m.has_homebrew();
    m.was_used_before();
    m.as_a_plugin(1, NO);
    m.has_all(&["get gh, with Homebrew", "Nothing was changed."]);
    m.has_no_heel();
    m.as_a_plugin(0, YES_TO_ALL);
    m.has("    type heel open");
    m.all_there();
}

#[test]
fn as_a_plugin_without_a_terminal_it_goes_on() {
    let m = machine(TOOLS);
    m.was_used_before();
    m.as_a_plugin(0, &["--none"]);
    m.has("    type heel open");
    m.all_there();
}

/// herdr's own question was only about Heel. herdr shows this, as the install then fails.
#[test]
fn as_a_plugin_without_a_terminal_it_gets_no_tool() {
    let m = machine(&["git", "jq", "herdr", "claude"]);
    m.has_homebrew();
    m.was_used_before();
    let before = m.now();
    m.as_a_plugin(1, &["--none"]);
    m.has_all(&["get gh, with Homebrew", "There is no terminal to ask you in, so nothing was changed"]);
    m.unchanged(&before);
}

// --- The folder that it's in ---

/// As a herdr plugin would: no terminal, no questions, and Heel in a folder of its own choosing.
#[test]
fn from_the_folder_it_is_in() {
    let m = machine(TOOLS);
    let folder = &m.copies("plugins/heel");
    let before = m.now();
    m.in_folder(1, folder, "--here");
    m.unchanged(&before);
    m.in_folder(0, folder, "--here --dry-run");
    m.has("Only a look");
    m.unchanged(&before);
    m.is_gone(format!("{folder}/dashboard/bin"));
    m.in_folder(0, folder, "--here --yes");
    assert_eq!(m.linked(), format!("{folder}/bin/heel"));
    assert!(m.has_file(m.in_home(".claude/hooks/herdr")), "herdr's hook isn't there");
    m.has("with a line in ~/.zshrc");
    m.lacks("put Heel");
    m.not_called("git clone");
    m.has_no_heel();
    let before = m.now();
    m.in_folder(0, folder, "--here --yes");
    m.has("Everything is there");
    m.unchanged(&before);
    // Piped, there is no such folder, wherever it runs.
    m.cd(folder);
    m.without_terminal(1, "--here --yes");
    m.has("--here is for the get.sh in a folder");
    m.unchanged(&before);
}

#[test]
fn the_folder_it_is_in_takes_nothing_over() {
    let m = machine(TOOLS);
    let (mine, plugin) = (m.clones_to("mine/heel"), m.copies("plugin"));
    let before = m.now();
    m.exits(1, [&format!("{plugin}/get.sh"), "--here", "--yes"]);
    m.has_all(&[&format!("Heel is in {mine} already"), &format!("{plugin}/install.sh --main")]);
    m.unchanged(&before);
}

fn may_run(file: &String) -> bool {
    fs::metadata(file).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

#[track_caller]
fn may(mode: u32, file: impl AsRef<Path>) {
    fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
}

// --- The stand-ins ---

const HERDR: &str = r#"#!/bin/sh
echo "herdr $*" >>"$FAKE/calls"
case "$*" in
  --version) echo "herdr 0.9.5" ;;
  --skill) echo skill ;;
  "integration status") if [ -e "$HOME/.claude/hooks/herdr" ]; then echo "claude: current (v11)"; else echo "claude: not installed (x)"; fi ;;
  "plugin list --json") echo "{\"result\":{\"plugins\":[$(cat "$FAKE/plugins" 2>/dev/null)]}}" ;;
  "plugin link "*) [ -e "$3/herdr-plugin.toml" ] || exit 1; echo '{"plugin_id":"heel"}' >"$FAKE/plugins" ;;
  "config check") echo "config: ok" ;;
  "server reload-config" | "--session default server reload-config") ;;
  "session list --json") echo '{"sessions":[{"name":"default","running":true}]}' ;;
  "integration install claude") [ -d "$HOME/.claude" ] || exit 1; mkdir -p "$HOME/.claude/hooks"; echo hook >"$HOME/.claude/hooks/herdr" ;;
  *) echo "herdr $*" >>"$FAKE/unknown"; exit 64 ;;
esac
"#;

const GH: &str = r#"#!/bin/sh
[ "$GH_TELEMETRY" = 0 ] || echo "gh $*, with telemetry" >>"$FAKE/unknown"
[ "$1" != auth ] || [ ! -e "$FAKE/logged-out" ] || exit 1
[ "$1 $2" != "auth status" ] || [ ! -e "$FAKE/offline" ] || exit 1
echo "gh version 1.2.3"
"#;

const BREW: &str = r#"#!/bin/bash
echo "brew $*" >>"$FAKE/calls"
[ "$HOMEBREW_NO_ANALYTICS" = 1 ] || echo "brew $*, with analytics" >>"$FAKE/unknown"
case "$*" in
  --cellar) echo "$T/cellar" ;;
  "install --formula "*)
    [ ! -e "$FAKE/brew-fails-$3" ] || { echo "Error: no bottle for $3"; exit 1; }
    cp "$T/got/$3" "$T/bin/$3" ;;
  *) echo "brew $*" >>"$FAKE/unknown"; exit 64 ;;
esac
"#;

const CURL: &str = r#"#!/bin/bash
url=${*: -1}
echo "curl $url" >>"$FAKE/calls"
[[ ! -e $FAKE/slow || $url != *$(cat "$FAKE/slow" 2>/dev/null) ]] || sleep 3
[[ $url != */panes-newest/key || ! -e $FAKE/pointer-moves ]] || { rm "$FAKE/pointer-moves"; printf 404; exit 22; }
[[ $url != */panes-* || ! -e $FAKE/refuses ]] || { cat "$FAKE/refuses"; exit 22; }
[[ $url != */panes-* || ! -e $FAKE/disk-full ]] || exit 23
[[ ! -e $FAKE/offline ]] || { echo "curl: (6) Could not resolve host" >&2; exit 6; }
case $url in
  file://*) exec "$REAL" "$@" ;;
  */eozsahin1993/herdr-heel/releases/latest) printf '%s' "${url%/latest}/tag/$(cat "$T/latest" 2>/dev/null || echo v0.1.0)"; exit ;;
  */jqlang/jq/releases/latest) printf '%s' "${url%/latest}/tag/jq-1.8.2"; exit ;;
  */cli/cli/releases/latest) printf '%s' "${url%/latest}/tag/v2.108.0"; exit ;;
esac
while [[ $# -gt 1 ]]; do [[ $1 != -o ]] || out=$2; shift; done
[[ -e $T/web/${url#https://} ]] || { echo "curl: (22) 404 $url" >&2; exit 22; }
cp "$T/web/${url#https://}" "$out"
"#;

/// Apple's, which puts its git in place at once.
const APPLE: &str = r#"#!/bin/sh
echo "xcode-select $*" >>"$FAKE/calls"
case $1 in
  -p) echo "$T/apple" ;;
  --install) mkdir -p "$T/apple/usr/bin"; cp "$T/got/git" "$T/apple/usr/bin/git"; cp "$T/got/git" "$T/bin/git" ;;
esac
"#;

/// The install.sh of then, as far as it matters here.
const OF_0_4_0: &str = r#"#!/usr/bin/env bash
[[ " $* " != *" --dry-run "* ]] || exit 0
echo "note     0.4.0 was here"
mkdir -p "$HOME/.local/bin" && ln -s "$(cd "$(dirname "$0")" && pwd)/bin/heel" "$HOME/.local/bin/heel"
"#;
