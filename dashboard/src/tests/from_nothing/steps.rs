//! What happens on that machine, one after the other, and what has to come of it.

use crate::machine::Machine;
use crate::Done;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, fs, thread};

const AT_GITHUB: &str = "https://github.com/eozsahin1993/herdr-heel";
/// What Claude's API says to everything.
const HELLO: &str = "Hello-from-the-coordinator";

/// This checkout, where it was when this was built.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// If it isn't so, it ends here.
fn must(is_so: bool, why: &str) -> Done {
    if is_so {
        Ok(())
    } else {
        Err(why.to_owned())
    }
}

/// Publishes that program as CI does it, but only for this run.
fn publishes(machine: &Machine, key: &str, program: &Path) -> Done {
    let panes = machine.work.join("panes");
    machine.writes(panes.join("panes-newest/key"), &format!("{key}\n"))?;
    let (folder, mut sums) = (panes.join(format!("panes-{key}")), String::new());
    let bytes = fs::read(program).map_err(|error| format!("{}: {error}", program.display()))?;
    let sum: String = <sha2::Sha256 as sha2::Digest>::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    for name in ["macos-arm64", "macos-x86_64", "linux-arm64", "linux-x86_64"] {
        sums += &format!("{sum}  heel-{name}\n");
    }
    machine.writes(folder.join("SHA256SUMS"), &sums)?;
    for name in ["macos-arm64", "macos-x86_64", "linux-arm64", "linux-x86_64"] {
        fs::write(folder.join(format!("heel-{name}")), &bytes).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    env::set_var("HEEL_PANES_URL", format!("file://{}", panes.display()));
    Ok(())
}

pub fn without_git(machine: &mut Machine) -> Done {
    let before = machine.files();
    // Without git, nobody can tell which program belongs to a checkout. There is only one, as a build takes the others away.
    let folder = root().join("dashboard/bin");
    let is_one =
        |file: &PathBuf| file.is_file() && file.file_name().is_some_and(|name| name.to_string_lossy().starts_with("heel-"));
    let built: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).filter(is_one).collect();
    let [built] = &built[..] else { return Err("there isn't one program here: run dashboard/build.sh first".to_owned()) };
    let name = built.to_string_lossy();
    publishes(machine, name.rsplit('-').next().unwrap_or_default(), built)?;
    must(!machine.runs(Command::new("bash").arg(root().join("get.sh")).arg("--yes"))?, "it went on without git")?;
    machine.has("git is missing, and only your system can install it")?;
    machine.has("apt-get install -y git")?;
    must(machine.is_as(&before), "it changed something")?;
    println!("ok    without git, it says how to get it");
    Ok(())
}

pub fn all(machine: &mut Machine) -> Done {
    let source = has_a_source(machine)?;
    let get = [
        "bash".to_owned(),
        "-c".to_owned(),
        r#"cat "$1" | bash -s -- --main "${@:2}""#.to_owned(),
        "_".to_owned(),
        root().join("get.sh").to_string_lossy().into_owned(),
    ];
    let get: Vec<&str> = get.iter().map(String::as_str).collect();
    installs(machine, &get)?;
    says_hello(machine)?;
    comes_back(machine)?;
    goes_away(machine)?;
    is_a_plugin(machine, &source)
}

/// This checkout, as the repository that get.sh clones.
fn has_a_source(machine: &mut Machine) -> Done<String> {
    let source = machine.work.join("source").to_string_lossy().into_owned();
    fs::create_dir(&source).map_err(|error| format!("{source}: {error}"))?;
    let copies = r#"set -o pipefail
      tar cf - -C "$1" --exclude=.git --exclude=./dashboard/bin --exclude=./dashboard/target --exclude=./tools/target . | tar xf - -C "$2" &&
        cd "$2" && git init -q . && git symbolic-ref HEAD refs/heads/main && git add -A &&
        git -c user.name=Test -c user.email=test@example.com commit -q -m Heel"#;
    machine.passes("bash", ["-c", copies, "_", &root().to_string_lossy(), &source])?;
    env::set_var("HEEL_REPO", &source);
    // The program of a change that isn't on main yet is published nowhere. Then it's the one that dashboard/build.sh has built from it.
    machine.passes("bash", ["-c", r#"source "$1/dashboard/binary.sh"; echo "$program_key""#, "_", &source])?;
    let key = machine.out.trim_end().to_owned();
    let sums = format!("{AT_GITHUB}/releases/download/panes-{key}/SHA256SUMS");
    if machine.passes("curl", ["-fsSLI", "-o", "/dev/null", &sums]).is_err() {
        let built = root().join(format!("dashboard/bin/heel-{key}"));
        must(
            built.is_file(),
            &format!("the program {key} isn't published, and not built here either: run dashboard/build.sh first"),
        )?;
        println!("note  the program {key} isn't published, so this has the one that was built here");
        publishes(machine, &key, &built)?;
    }
    Ok(source)
}

fn installs(machine: &mut Machine, get: &[&str]) -> Done {
    let before = machine.files();
    must(!machine.in_terminal(&["--none"], get)?, "without a terminal it went on")?;
    machine.has("There is no terminal to ask you in")?;
    must(!machine.in_terminal(&["Go ahead?", r"n\r"], get)?, "it took n for a yes")?;
    must(machine.is_as(&before), "it changed something before a yes")?;
    println!("ok    without a yes, nothing changes");

    must(machine.in_terminal(&["Go ahead?", r"\r", "A key for it", r"\r"], get)?, "it didn't install")?;
    machine.has("heel init")?;
    let path = format!("{}:{}", machine.home.join(".local/bin").display(), machine.home.join("tools").display());
    for tool in ["claude", "herdr", "gh", "jq", "heel"] {
        let runs = machine.runs(Command::new("env").arg(format!("PATH={path}")).args([tool, "--version"]))?;
        must(runs, &format!("{tool} doesn't run"))?;
    }
    machine
        .runs(Command::new("bash").args(["-c", r#"bash -ic 'command -v heel' 2>/dev/null; cat "$HOME"/.bash* 2>/dev/null"#]))?;
    machine.has(".local/bin")?;
    must(has_plugin(machine)?, "herdr doesn't have the plugin")?;
    machine.passes(machine.bin("herdr"), ["config", "check"]).map_err(|_| "herdr doesn't take its config with the key")?;
    println!("ok    everything is installed, and runs");

    let before = machine.files();
    must(machine.in_terminal(&[], get)?, "a second time, it failed")?;
    machine.has("Everything is there")?;
    must(machine.is_as(&before), "a second time, it changed something")?;
    println!("ok    a second time, there is nothing to do");
    Ok(())
}

fn herdr(machine: &Machine, words: &[&str]) -> Done<Value> {
    let asked = Command::new(machine.bin("herdr")).args(words).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let asked = asked.map_err(|error| format!("herdr: {error}"))?;
    Ok(serde_json::from_slice::<Value>(&asked.stdout).map(|said| said["result"].clone()).unwrap_or_default())
}

/// Those of that list, such as the agents of `herdr agent list`.
fn rows(machine: &Machine, kind: &str) -> Done<Vec<Value>> {
    Ok(herdr(machine, &[kind, "list"])?[format!("{kind}s")].as_array().cloned().unwrap_or_default())
}

fn has_plugin(machine: &Machine) -> Done<bool> {
    let all = herdr(machine, &["plugin", "list", "--json"])?;
    Ok(all["plugins"].as_array().is_some_and(|all| all.iter().any(|one| one["plugin_id"] == "heel")))
}

fn names(agents: &[Value]) -> String {
    let mut names: Vec<&str> = agents.iter().map(|one| one["name"].as_str().unwrap_or("null")).collect();
    names.sort_unstable();
    names.join(" ")
}

const BOTH: &str = "website-coord website-general";

/// Until it's so, or not within that many looks, half a second between them.
fn within(looks: u32, mut is_so: impl FnMut() -> Done<bool>) -> Done<bool> {
    for _ in 0..looks {
        if is_so()? {
            return Ok(true);
        }
        thread::sleep(Duration::from_millis(500));
    }
    is_so()
}

/// A project that Claude Code hasn't seen. Someone who has used Claude Code before, with a made-up key.
fn says_hello(machine: &mut Machine) -> Done {
    let project = machine.home.join("code/website");
    fs::create_dir_all(&project).and_then(|()| env::set_current_dir(&project)).map_err(|error| error.to_string())?;
    machine.passes("git", ["init", "-q", "."])?;
    let first = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-q", "--allow-empty", "-m", "first"];
    machine.passes("git", first)?;
    let key = "sk-ant-api03-made-up-for-a-throwaway-home-0123456789abcdef";
    env::set_var("ANTHROPIC_API_KEY", key);
    let known = json!({"hasCompletedOnboarding": true, "theme": "dark",
        "customApiKeyResponses": {"approved": [&key[key.len() - 20..]], "rejected": []}});
    machine.writes(machine.home.join(".claude.json"), &known.to_string())?;
    let port = machine.work.join("port");
    let this = env::current_exe().map_err(|error| error.to_string())?;
    // It ends with the group of all this.
    let api = Command::new(this).arg("api").arg(&port).arg(HELLO).stdin(Stdio::null()).stdout(Stdio::null()).spawn();
    api.map_err(|error| format!("no API: {error}"))?;
    let asks = || fs::read_to_string(&port).unwrap_or_default();
    must(within(20, || Ok(!asks().is_empty()))?, "Claude's API didn't start")?;
    env::set_var("ANTHROPIC_BASE_URL", format!("http://127.0.0.1:{}", asks()));

    let heel = machine.bin("heel").to_string_lossy().into_owned();
    let init = [heel.as_str(), "init"];
    must(!machine.in_terminal(&["Trust", r"\r"], &init)?, "it started in a folder that isn't trusted")?;
    machine.has("nothing was started")?;
    must(machine.passes(machine.bin("herdr"), ["workspace", "list"]).is_err(), "it started herdr")?;
    println!("ok    without trust, nothing starts");

    // herdr's screen, with its list of spaces, comes first: what is typed before that is lost. The hello may be drawn there in pieces, so
    // this asks herdr what is in the coordinator's pane.
    let hello = format!(r#"$ "$HOME/.local/bin/herdr" agent read website-coord | grep "{HELLO}""#);
    let leaves = ["Opening herdr", "", "spaces", "", &hello, r"\x02", "", "q"];
    // Yes is the second answer. Then Enter takes the settings as they are, herdr opens on the coordinator, and ctrl+b q leaves it.
    let steps = [&["Trust", r"\x1b[B", "", r"\r", "how it will work here", r"\r"][..], &leaves].concat();
    must(machine.in_terminal(&steps, &init)?, "no coordinator said hello")?;
    let agents = names(&rows(machine, "agent")?);
    must(agents == BOTH, &format!("herdr has other agents: {agents}"))?;
    println!("ok    from a plain terminal, the coordinator says hello");
    must(machine.in_terminal(&leaves, &init)?, "a second time, it didn't bring the coordinator back")?;
    let agents = names(&rows(machine, "agent")?);
    must(agents == BOTH, &format!("a second time, there are others: {agents}"))?;
    println!("ok    a second time, it brings the same one back");
    Ok(())
}

/// herdr starts the coordinator's Claude again as its hook has told it to, and none for general, which has no conversation yet. The plugin
/// sees to that one.
fn comes_back(machine: &mut Machine) -> Done {
    let both = machine.work.join("both-are-back");
    let script = r#"PATH="$HOME/.local/bin:$PATH"
herdr agent read website-coord | grep "herdr was restarted, so this goes on" >/dev/null || exit 1
for pane in $(herdr pane list | jq -r '.result.panes[] | select(.agent == "claude") | .pane_id'); do herdr pane process-info --pane "$pane"; done \
  | jq -es '[.[].result.process_info.foreground_processes[] | select((.argv // []) | index("--remote-control"))] | length == 2' >/dev/null
"#;
    machine.writes(&both, script)?;
    machine.runs(Command::new(machine.bin("herdr")).args(["server", "stop"]))?;
    thread::sleep(Duration::from_secs(1));
    let look = format!("$ bash '{}'", both.display());
    let herdr_at = machine.bin("herdr").to_string_lossy().into_owned();
    if !machine.in_terminal(&["spaces", "", &look, r"\x02", "", "q"], &[&herdr_at])? {
        let log = herdr(machine, &["plugin", "log", "list", "--plugin", "heel", "--limit", "1"])?;
        for one in log["logs"].as_array().into_iter().flatten() {
            println!("{}\n{}", one["stdout"].as_str().unwrap_or_default(), one["stderr"].as_str().unwrap_or_default());
        }
        return Err("after a restart of herdr, the two sessions didn't come back".to_owned());
    }
    // herdr knows a Claude that is still starting by no name yet, and an /exit for it would be lost.
    let rest = within(60, || {
        let mut agents = rows(machine, "agent")?;
        agents.retain(|one| one["agent_status"] == "idle" || one["agent_status"] == "done");
        Ok(names(&agents) == BOTH)
    })?;
    if !rest {
        let agents = Value::from(rows(machine, "agent")?);
        return Err(format!("after a restart of herdr, the two sessions didn't come to rest: {agents}"));
    }
    let panes = rows(machine, "pane")?;
    let is_claude = |one: &&Value| one["agent"] == "claude";
    let left: Vec<&Value> = panes
        .iter()
        .filter(|one| panes.iter().filter(is_claude).any(|other| other["workspace_id"] == one["workspace_id"]))
        .filter(|one| !is_claude(one) && one["label"].as_str().unwrap_or_default().is_empty())
        .map(|one| &one["pane_id"])
        .collect();
    must(left.is_empty(), &format!("after a restart of herdr, there are panes that nobody needs: {left:?}"))?;
    println!("ok    after a restart of herdr, both sessions come back by themselves, and leave no other pane open");
    Ok(())
}

fn goes_away(machine: &mut Machine) -> Done {
    let uninstall = |machine: &mut Machine| machine.runs(Command::new(machine.bin("heel")).args(["uninstall", "--yes"]));
    must(!uninstall(machine)?, "it uninstalled itself under a running coordinator")?;
    for name in BOTH.split(' ') {
        machine.runs(Command::new(machine.bin("herdr")).args(["agent", "prompt", name, "/exit"]))?;
    }
    within(40, || Ok(rows(machine, "agent")?.is_empty()))?;
    must(uninstall(machine)?, "it didn't uninstall")?;
    let is_there =
        [".local/bin/heel", ".local/share/heel", ".claude/skills/heel"].iter().any(|one| machine.home.join(one).exists());
    must(!is_there && !has_plugin(machine)?, "it's still there")?;
    println!("ok    it's uninstalled");
    Ok(())
}

/// This checkout as the repo that herdr asks GitHub for, with the number of the latest release, as get.sh asks for that.
fn is_a_plugin(machine: &mut Machine, source: &str) -> Done {
    let latest = format!("{AT_GITHUB}/releases/latest");
    let asks = ["-fsSLI", "-o", "/dev/null", "-w", "%{url_effective}", &latest];
    machine.passes("curl", asks).map_err(|_| "can't reach GitHub")?;
    let version = machine.out.rsplit('/').next().unwrap_or_default().to_owned();
    machine.passes("git", ["-C", source, "tag", &version])?;
    let (config, instead) = (machine.home.join(".gitconfig"), format!("url.{source}.insteadOf"));
    for at in [AT_GITHUB.to_owned(), format!("{AT_GITHUB}.git")] {
        machine.passes("git", ["config", "--file", &config.to_string_lossy(), "--add", &instead, &at])?;
    }
    let herdr_at = machine.bin("herdr").to_string_lossy().into_owned();
    let install = [herdr_at.as_str(), "plugin", "install", "eozsahin1993/herdr-heel"];
    let steps = ["Install this plugin?", r"y\r", "A key for it", r"\r"];
    must(machine.in_terminal(&steps, &install)?, "the plugin didn't install")?;
    machine.has("Ready. In herdr")?;
    must(has_plugin(machine)?, "herdr doesn't have the plugin")?;
    let is_at = fs::read_link(machine.bin("heel")).unwrap_or_default();
    must(is_at == machine.home.join(".local/share/heel/bin/heel"), "heel isn't where get.sh puts it")?;
    machine.passes(machine.bin("heel"), ["--version"]).map_err(|_| "heel doesn't run")?;
    println!("ok    as a plugin of herdr, it's the same install");
    Ok(())
}
