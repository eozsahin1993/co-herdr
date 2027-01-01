//! install.sh, mostly with --dry-run, and what gets Heel's program: dashboard/fetch.sh. Also the frontmatter of the skills that it links.

use crate::check::{of_the_repo, root, until, Check};
use crate::heel::{here, link, links, names, program, Snapshot};
use std::fs;
use std::path::Path;

/// As most of these begin: with that skill of this checkout linked already.
fn home() -> Check {
    let c = Check::new();
    links(here("skills/heel-settings"), c.in_home(".claude/skills/heel-settings"));
    c
}

fn install() -> String {
    here("install.sh")
}

fn settings() -> String {
    here("skills/heel-settings/settings.sh")
}

#[track_caller]
fn dry_run(c: &Check) {
    let before = c.of_home();
    c.passes([&install(), "--dry-run"]);
    before.is(&c.of_home());
}

/// Once more, and it changes nothing.
#[track_caller]
fn nothing_is_left(c: &Check, install: &str) {
    let before = c.of_home();
    c.passes([install]);
    ["linked ", "tidied", "removed "].iter().for_each(|text| c.lacks(text));
    before.is(&c.of_home());
}

/// Nor has it taken its own links for someone else's.
#[track_caller]
fn no_link_is_dead(c: &Check) {
    assert_eq!(c.tells(["find", &c.in_home(""), "-type", "l", "!", "-exec", "test", "-e", "{}", ";", "-print"]), "");
    assert_eq!(c.tells(["find", &c.in_home(""), "-name", "*.before-*"]), "");
}

/// The value of that setting, which is all that comes on the first stream.
fn value(c: &Check, settings: &str, words: &str) -> String {
    let asks = format!(r#""$1" {words} 2>/dev/null"#);
    c.tells(["bash", "-c", &asks, "_", settings])
}

/// The same words, with a program in front.
fn with<'a>(program: &'a str, words: &'a str) -> Vec<&'a str> {
    [program].into_iter().chain(words.split(' ')).collect()
}

#[test]
fn an_empty_home_is_reported_and_left_empty() {
    let c = Check::new();
    c.has_a_new_home("empty");
    dry_run(&c);
    let (home, root) = (c.in_home(""), root());
    let (home, root) = (home.trim_end_matches('/'), root.display());
    c.has(&format!("would link {home}/.local/bin/heel -> {root}/bin/heel"));
    c.has(&format!("would make {home}/.config/heel, for your settings, and {home}/.local/state/heel, for what scripts remember"));
    c.has(&format!("would link {home}/.config/heel/coordinator.md -> {root}/roles/coordinator.md"));
    c.has(&format!("would link {home}/.config/heel/dashboard -> {root}/dashboard"));
    for skill in skills() {
        c.has(&format!("would link {home}/.claude/skills/{skill} -> {root}/skills/{skill}"));
    }
    c.lacks("/.claude/themes");
    c.has("would install herdr's skill");
}

#[test]
fn files_in_the_way_are_reported_and_left_alone() {
    let c = home();
    c.write(c.in_home(".local/bin/heel"), "mine\n");
    links("nowhere", c.in_home(".claude/skills/heel-watch"));
    c.has_herdrs_skill();
    c.write(c.in_home(".claude/coordinator/projects/app.md"), "old\n");
    dry_run(&c);
    let heel = c.in_home(".local/bin/heel");
    c.has(&format!("would keep {heel} as {heel}.before-heel"));
    c.has(&format!("would keep {} as", c.in_home(".claude/skills/heel-watch")));
    let (old, new) = (c.in_home(".claude/coordinator/projects/app.md"), c.in_home(".config/heel/projects/app.md"));
    c.has(&format!("would move {old} to {new}"));
    c.has(&format!("ok       {}", c.in_home(".claude/skills/herdr/SKILL.md")));
}

#[test]
fn links_already_there_are_ok() {
    let c = home();
    dry_run(&c);
    let skill = c.in_home(".claude/skills/heel-settings");
    c.has(&format!("ok       {skill}"));
    c.lacks(&format!("would link {skill}"));
}

#[test]
fn remote_control_for_every_session_is_pointed_out() {
    let c = home();
    c.write(c.in_home(".claude/settings.json"), "{\"remoteControlAtStartup\": true}\n");
    dry_run(&c);
    c.has("remoteControlAtStartup is true");
}

#[test]
fn herdrs_integration_is_pointed_out_when_missing() {
    let c = home();
    dry_run(&c);
    c.lacks("herdr integration install");
    c.write("fake/no-integration", "");
    dry_run(&c);
    c.has("run herdr integration install claude in a terminal");
}

/// herdr's front page is another program.
#[test]
fn without_herdr_it_says_where_to_get_it() {
    let c = home();
    for tool in "bash basename dirname readlink git jq sed grep awk cat cut tr uname mktemp rm".split(' ') {
        links(c.tells(["sh", "-c", "command -v \"$1\"", "_", tool]), c.at(&format!("bin/{tool}")));
    }
    c.passes([&format!("PATH={}", c.at("bin")), &install(), "--dry-run"]);
    c.has_all(&["missing  herdr", "(https://herdr.dev/tui/)"]);
}

/// As after /coordinator became /heel. What isn't ours stays: a file, a folder, and a link to elsewhere, also one that leads nowhere.
#[test]
fn links_to_what_is_gone_are_removed() {
    let c = home();
    c.has_herdrs_skill();
    c.write(c.in_home(".claude/skills/watch/SKILL.md"), "mine\n");
    fs::create_dir_all(c.at("mine/skills/review")).unwrap();
    let gone = [
        (".claude/skills/coordinator", "skills/coordinator"),
        (".claude/themes/heel-gone.json", "themes/heel-gone.json"),
        (".local/bin/coordinator", "bin/coordinator"),
    ];
    let gone = gone.map(|(file, to)| (c.in_home(file), to));
    gone.iter().for_each(|(file, to)| links(here(to), file));
    let theirs = [(".claude/skills/theirs", "gone"), (".claude/skills/review", "mine/skills/review")];
    let theirs = [theirs[0], theirs[1], (".local/bin/theirs", "gone/bin/theirs")].map(|(file, to)| (c.in_home(file), to));
    theirs.iter().for_each(|(file, to)| links(c.at(to), file));
    let before = c.in_home(".claude/skills/coordinator.before-heel");
    fs::create_dir(&before).unwrap();
    dry_run(&c);
    gone.iter().for_each(|(file, _)| c.has(&format!("would remove {file},")));
    ["theirs", "skills/review", "skills/watch"].iter().for_each(|text| c.lacks(text));
    c.passes([&install()]);
    for (file, _) in &gone {
        c.has(&format!("removed  {file},"));
        c.is_gone(file);
    }
    c.has("a session that has been open since before");
    theirs.iter().for_each(|(file, to)| assert_eq!(link(file), c.at(to), "it removed a link to elsewhere"));
    assert_eq!(c.text(c.in_home(".claude/skills/watch/SKILL.md")), "mine\n");
    c.has(&format!("{before} is yours"));
    assert_eq!(link(c.in_home(".claude/skills/heel")), here("skills/heel"));
    c.passes([&install()]);
    c.lacks("open since before");
}

// --- The program ---

/// The only one there is the one that belongs to that clone.
#[track_caller]
fn is_fetched(c: &Check, clone: &str) {
    let (name, bin) = (format!("heel-{}", c.key_of(clone)), format!("{clone}/dashboard/bin"));
    let settings = names(&bin).into_iter().find(|name| name.starts_with("settings-")).expect("settings.sh has no program");
    assert_eq!(c.in_bin(clone), format!("{name} {settings}"));
    assert_eq!(link(format!("{bin}/{settings}")), name);
    c.tells([&format!("{bin}/{name}"), "theme"]);
}

#[test]
fn the_program_is_fetched_and_goes_with_the_clone() {
    let c = home();
    let clone = &c.copies("heel");
    c.publishes(clone);
    c.has_herdrs_skill();
    let (bin, unused) = (format!("{clone}/dashboard/bin"), format!("{clone}/dashboard/bin/unused"));
    let (fetch, install) = (format!("{clone}/dashboard/fetch.sh"), format!("{clone}/install.sh"));
    let (show, heel) = (format!("{clone}/dashboard/show.sh"), format!("{clone}/bin/heel"));
    let before = c.of_home();
    c.passes([&fetch, "--dry-run"]);
    c.has(&format!("would download file://{}/panes-", c.at("panes")));
    c.is_gone(&bin);
    // A dry run needs it too. It's the only thing that it leaves, and only in the clone, which doesn't count as installed from then.
    c.passes([&install, "--dry-run"]);
    c.has(&format!("installed {bin}/heel-"));
    c.has(&format!("would link {} -> {heel}", c.in_home(".local/bin/heel")));
    before.is(&c.of_home());
    is_fetched(&c, clone);
    assert!(c.has_file(&unused), "it counts as installed");
    fs::remove_dir_all(&bin).unwrap();
    c.passes([&install]);
    c.has(&format!("installed {bin}/heel-"));
    is_fetched(&c, clone);
    assert!(!c.has_file(&unused), "it doesn't count as installed");
    c.passes([&install]);
    c.has(&format!("ok       {bin}/heel-"));
    // It still does if someone clears what git ignores, and anything but an install gets the program again.
    fs::remove_dir_all(&bin).unwrap();
    c.passes([&show, "usage", "--once"]);
    is_fetched(&c, clone);
    assert!(!c.has_file(&unused), "it doesn't count as installed any more");
    // A git pull that changes the program: the next pane gets the new one.
    c.adds("heel/agents/claude-logs.rs", "// changed");
    c.publishes(clone);
    c.passes([&show, "usage", "--once"]);
    c.has_all(&["getting  Heel's program", "tokens today"]);
    is_fetched(&c, clone);
    // herdr's bar can't wait for it: it's there a moment later.
    c.adds("heel/agents/claude-logs.rs", "// again");
    c.publishes(clone);
    c.exits(1, [&heel, "bar"]);
    c.has("is being fetched");
    let new = format!("{bin}/heel-{}", c.key_of(clone));
    until("the new program is there", || Path::new(&new).exists());
    c.passes([&heel, "bar"]);
    // One that changes something else needs nothing new.
    c.adds("heel/dashboard/open.sh", "# changed");
    fs::remove_dir_all(c.at("panes")).unwrap();
    c.passes([&fetch]);
    c.has("ok  ");
}

/// A computer for which nobody makes one.
const PLAN9: &str = "#!/bin/sh\necho Plan9\n";

#[test]
fn without_the_program_it_says_what_to_do() {
    let c = home();
    let clone = &c.copies("heel");
    c.has_herdrs_skill();
    let before = c.of_home();
    let (install, fetch) = (format!("{clone}/install.sh"), format!("{clone}/dashboard/fetch.sh"));
    // Not published yet, or a change of one's own. Nothing is installed then, and it doesn't count as installed.
    c.set("HEEL_PANES_URL", format!("file://{}", c.at("panes")));
    c.set("HEEL_FETCH_PAUSE", "0");
    c.exits(1, [&install]);
    c.has_all(&[&format!("Heel's program, which {install} needs"), "isn't published yet", "CI builds it within minutes"]);
    c.has_all(&[&format!("{clone}/dashboard/build.sh"), &format!("then run this again: {install}.")]);
    c.has(&format!("nothing was installed, and nothing outside of {clone} was changed"));
    before.is(&c.of_home());
    assert!(c.has_file("heel/dashboard/bin/unused"), "it counts as installed");
    // The words are looked at before anything is fetched, and are part of what to run again.
    c.exits(2, [&install, "--dryrun"]);
    assert_eq!(c.out(), "usage: ./install.sh [--dry-run] [--main]");
    c.exits(1, [&install, "--main"]);
    c.has(&format!("then run this again: {install} --main."));
    c.exits(1, [&format!("{clone}/dashboard/show.sh"), "usage", "--once"]);
    c.has("isn't published yet");
    c.passes([&format!("{clone}/dashboard/sidebar.sh"), "--update"]);
    assert_eq!(c.out(), "", "install.sh has said it already");
    has_no_settings(&c, clone);
    c.publishes_with(clone, "0000");
    c.exits(1, [&install]);
    c.has("its checksum is wrong");
    before.is(&c.of_home());
    assert_eq!(c.in_bin(clone), "failed");
    let published = c.var("HEEL_PANES_URL");
    c.set("HEEL_PANES_URL", "http://127.0.0.1:1");
    c.exits(1, [&fetch]);
    c.has_all(&["the download failed: curl: (7)", "Are you online?"]);
    has_no_settings(&c, clone);
    c.set("HEEL_PANES_URL", published);
    c.tool("uname", PLAN9);
    c.exits(3, [&c.with_bin(), &fetch]);
    c.has_all(&["no ready-made one for Plan9", "https://rustup.rs"]);
    c.exits(1, [&c.with_bin(), &install]);
    c.has_all(&["no ready-made one for Plan9", &format!("build.sh. Then run this again: {install}")]);
}

/// Nothing is said that could be taken for a value, and nobody goes on without.
#[track_caller]
fn has_no_settings(c: &Check, clone: &str) {
    let settings = format!("{clone}/skills/heel-settings/settings.sh");
    for command in ["get Merge", "get Permissions", "show", "line", "set Merge me"] {
        let asks = format!(r#""$1" --project app {command} 2>/dev/null"#);
        assert_ne!(c.run(["bash", "-c", &asks, "_", &settings]), 0, "{command}");
        assert_eq!(c.out(), "", "{command}");
    }
    c.exits(1, [&settings, "--project", "app", "get", "Merge"]);
    c.has("no setting can be read or changed");
}

/// What the user typed is what they can run again, not a script that they have never heard of.
#[test]
fn what_the_user_ran_is_named() {
    let c = home();
    let clone = &c.copies("heel");
    c.publishes(clone);
    c.has_herdrs_skill();
    c.passes([&format!("{clone}/install.sh"), "--main"]);
    fs::remove_dir_all(c.at("panes")).unwrap();
    fs::remove_dir_all(c.at("heel/dashboard/bin")).unwrap();
    c.set("HEEL_FETCH_PAUSE", "0");
    let heel = format!("{clone}/bin/heel");
    for command in "report|usage|settings --once|sidebar|resume app|open|help|init --no-repo|key app|layout report".split('|') {
        c.exits(1, &with(&heel, command)[..]);
        if !command.starts_with("layout") {
            c.has(&format!("missing  Heel's program, which heel {command} needs: it isn't published yet"));
        }
        c.has(&format!("then run this again: heel {command}."));
    }
    c.exits(1, [&heel, "web", &c.at("my web")]);
    c.has(&format!("then run this again: heel web {}.", c.at("my\\ web")));
    // Without heel it's the script itself.
    for command in ["skills/heel-watch/quiet.sh", "skills/heel-settings/settings.sh show"] {
        let command = format!("{clone}/{command}");
        c.exits(1, &command);
        c.has(&format!("which {} needs", command.split(' ').next().unwrap()));
    }
    // The program and all that it starts know nothing of it.
    let program = format!("{clone}/dashboard/bin/heel-{}", c.key_of(clone));
    c.script(program, "#!/bin/sh\necho \"ran: ${HEEL_RAN-nothing}\"\n");
    for command in ["report", "help", "settings --once"] {
        c.passes(&with(&heel, command)[..]);
        assert_eq!(c.out(), "ran: nothing", "{command}");
    }
}

/// The next calls of the curl in `bin/`: "<exit status> <http status> <words>", with status 0 the words are the file, or - for the
/// real one, as all calls after these.
fn curl_says(c: &Check, next: &[&str]) {
    c.write("next", next.iter().map(|line| format!("{line}\n")).collect::<String>());
    c.write("asked", "");
    let real = c.real("curl");
    let t = c.at("");
    c.tool(
        "curl",
        &format!(
            r#"#!/bin/bash
echo "${{!#}}" >>"{t}/asked"
next=$(head -n 1 "{t}/next"); sed 1d "{t}/next" >"{t}/rest"; mv "{t}/rest" "{t}/next"
[[ -n $next && $next != - ]] || exec "{real}" "$@"
read -r status code words <<<"$next"
while [[ $1 != -o ]]; do shift; done
if [[ $status == 0 ]]; then echo "$words" >"$2"; else echo "curl: ($status) $words" >&2; fi
printf %s "$code"; exit "$status"
"#
        ),
    );
}

/// A clone whose program is published, and a fetch that doesn't wait between two tries.
fn published() -> (Check, String) {
    let c = home();
    let clone = c.copies("heel");
    c.publishes(&clone);
    c.set("HEEL_FETCH_PAUSE", "0");
    (c, clone)
}

/// The connection can break for a moment, and a broken file is as good as none.
#[test]
fn a_download_that_breaks_is_tried_again() {
    let (c, clone) = published();
    for broken in [
        &["35 000 TLS connect error"][..],
        &["22 503 The requested URL returned error: 503"],
        &["0 200 <html>log in</html>"],
        &["-", "18 200 transfer closed with outstanding read data remaining"],
        &["-", "0 200 half of it"],
        &["28 000 Connection timed out", "-", "56 200 Connection reset by peer"],
    ] {
        let _ = fs::remove_dir_all(c.at("heel/dashboard/bin"));
        curl_says(&c, broken);
        c.passes([&c.with_bin(), &format!("{clone}/dashboard/fetch.sh")]);
        c.has("installed ");
        c.lacks("missing");
        is_fetched(&c, &clone);
    }
}

#[test]
fn what_went_wrong_with_a_download_is_said() {
    let (c, clone) = published();
    // What curl does, how the fetch ends, how often it asked, and what it says.
    let breaks = |curl: &str, status: i32, times: usize, words: &[&str]| {
        curl_says(&c, &[curl; 4]);
        c.exits(status, [&c.with_bin(), &format!("{clone}/dashboard/fetch.sh")]);
        c.has_all(words);
        assert_eq!(c.text("asked").lines().count(), times, "{curl}");
        assert_eq!(c.in_bin(&clone), "failed", "{curl}");
    };
    // Three times the same, and never that somebody is offline who isn't.
    let reset = "the download failed: curl: (56) Recv failure: Connection reset by peer";
    breaks("56 000 Recv failure: Connection reset by peer", 1, 3, &[reset, "Run this again"]);
    c.lacks("online");
    let busy = "the server answered with the error 503";
    breaks("22 503 The requested URL returned error: 503", 1, 3, &[busy, "Run this again"]);
    c.lacks("published");
    breaks("22 403 The requested URL returned error: 403", 1, 3, &["the error 403"]);
    c.lacks("published");
    let offline = "Could not resolve host: github.com";
    breaks(&format!("6 000 {offline}"), 1, 3, &[offline, "Are you online?"]);
    breaks("23 200 Failure writing output to destination", 1, 3, &["Failure writing output", "Is there room on the disk?"]);
    breaks("0 200 <html>log in</html>", 1, 3, &["isn't the list of checksums", "want you to log in first?"]);
    // That it isn't there is an answer: once is enough.
    breaks("22 404 The requested URL returned error: 404", 4, 1, &["isn't published yet"]);
}

#[test]
fn a_file_with_a_wrong_checksum_is_never_kept_or_run() {
    let c = home();
    let clone = c.copies("heel");
    c.publishes_with(&clone, "0000");
    c.set("HEEL_FETCH_PAUSE", "0");
    let panes = c.at(&format!("panes/panes-{}", c.key_of(&clone)));
    for file in names(&panes).iter().filter(|name| name.starts_with("heel-")) {
        c.script(format!("{panes}/{file}"), &format!("#!/bin/sh\ntouch '{}'\n", c.at("ran")));
    }
    c.exits(1, [&format!("{clone}/dashboard/fetch.sh")]);
    c.has("its checksum is wrong");
    assert!(!c.has_file("ran"), "it ran");
    assert_eq!(c.in_bin(&clone), "failed");
}

/// What only changes the panes leaves the settings with the program from before.
#[test]
fn the_settings_outlive_a_change_of_the_panes() {
    let c = home();
    let clone = &c.copies("heel");
    c.publishes(clone);
    let settings = &format!("{clone}/skills/heel-settings/settings.sh");
    let merge = || value(&c, settings, "--project app get Merge");
    // Nobody ran install.sh yet: it gets the program itself.
    c.passes([settings, "--project", "app", "set", "Merge", "me"]);
    assert_eq!(merge(), "me");
    is_fetched(&c, clone);
    for one in ["report/mod.rs", "settings/view/pane.rs", "settings/tests/mod.rs", "../../agents/claude-logs.rs"] {
        c.adds(&format!("heel/dashboard/src/{one}"), "// changed");
    }
    fs::remove_dir_all(c.at("panes")).unwrap();
    assert_eq!(merge(), "me");
    // Nor does a fetch take away the link that another one is just making. One that was stopped halfway goes.
    let bin = format!("{clone}/dashboard/bin");
    let key = names(&bin).into_iter().find(|name| name.starts_with("settings-")).expect("it's there");
    c.publishes(clone);
    let [making, stopped] = [std::process::id(), 999_999].map(|by| format!("{bin}/{key}.{by}"));
    links("x", &making);
    links("x", &stopped);
    c.passes([&format!("{clone}/dashboard/fetch.sh")]);
    assert!(c.has_file(&making) && !c.has_file(&stopped), "{:?}", names(&bin));
    fs::remove_file(making).unwrap();
    fs::remove_dir_all(c.at("panes")).unwrap();
    // But never one that may have other rules, or know an agent's models otherwise.
    let models = c.text("heel/agents/claude.rs");
    c.adds("heel/agents/claude.rs", "// changed");
    has_no_settings(&c, clone);
    c.write("heel/agents/claude.rs", models);
    assert_eq!(merge(), "me");
    c.adds("heel/dashboard/src/settings/logic/catalog.rs", "// changed");
    has_no_settings(&c, clone);
    c.publishes(clone);
    assert_eq!(merge(), "me");
    is_fetched(&c, clone);
}

/// As deep as it is: else a clone would keep the program from before, without a word.
#[test]
fn a_change_in_any_folder_needs_a_new_program() {
    let c = home();
    let clone = c.copies("heel");
    // The checksum of its program, and the one for the settings.
    let keys = || {
        let asks =
            r#"source "$1/dashboard/binary.sh"; source "$1/dashboard/settings-program.sh"; echo "$program_key $settings_key""#;
        let said = c.tells(["bash", "-c", asks, "_", &clone]);
        let (program, settings) = said.split_once(' ').expect("there are two");
        assert!(!program.is_empty() && !settings.is_empty() && !settings.contains(' '), "{said}");
        (program.to_owned(), settings.to_owned())
    };
    let new = |file: &str| c.write(format!("heel/dashboard/src/{file}"), "// new\n");
    let mut was = keys();
    // Those of the tests change neither.
    new("report/a/b/tests/c.rs");
    new("settings/a/b/tests/c.rs");
    assert_eq!(keys(), was);
    for folder in ["a", "a/b"] {
        new(&format!("report/{folder}/c.rs"));
        let now = keys();
        assert!(now.0 != was.0 && now.1 == was.1, "report/{folder}: from {was:?} to {now:?}");
        was = now;
        new(&format!("settings/{folder}/c.rs"));
        let now = keys();
        assert!(now.0 != was.0 && now.1 != was.1, "settings/{folder}: from {was:?} to {now:?}");
        was = now;
    }
}

// --- The skills ---

/// Those of Heel that are linked, by their names.
fn skills() -> Vec<String> {
    let all: Vec<String> = names(here("skills")).into_iter().filter(|name| name.starts_with("heel")).collect();
    assert!(all.len() > 3, "{all:?}");
    all
}

/// In double quotes, a description is YAML when it's a JSON string: no YAML parser needed.
#[test]
fn every_skills_description_is_whole() {
    let c = Check::new();
    for skill in names(here("skills")).iter().filter(|name| Path::new(&here(&format!("skills/{name}/SKILL.md"))).exists()) {
        let text = of_the_repo(format!("skills/{skill}/SKILL.md"));
        let line = text.lines().find_map(|line| line.strip_prefix("description: ")).unwrap_or_default();
        let is_string = ["jq", "-en", "--argjson", "text", line, "$text | type == \"string\""];
        assert!(c.run(is_string) == 0, "{skill}: its description breaks off, or isn't in double quotes");
    }
}

/// /heel is the user's alone. The rest is the agents', and stays out of the / menu. Claude must be able to invoke those: the
/// coordinator starts leads and changes settings on its own.
#[test]
fn only_heel_is_in_the_menu() {
    for skill in skills() {
        let text = of_the_repo(format!("skills/{skill}/SKILL.md"));
        let has = |wanted: &str| text.lines().any(|line| line == wanted);
        let sets = |name: &str| text.lines().any(|line| line.starts_with(name));
        assert!(has(&format!("name: {skill}")), "{skill} has another name inside");
        if skill == "heel" {
            assert!(has("disable-model-invocation: true"), "Claude could start /heel");
            assert!(!sets("user-invocable:"), "/heel isn't in the menu");
        } else {
            assert!(has("user-invocable: false"), "{skill} is in the menu");
            assert!(!sets("disable-model-invocation:"), "agents can't use {skill}");
        }
    }
}

/// It comes first in a list larger than a pipe holds.
#[test]
fn gh_stack_is_found_in_a_long_list() {
    let c = home();
    let list =
        r#"BEGIN { print "gh stack\tgithub/gh-stack\tv1"; for (i = 0; i < 50000; i++) print "gh other\texample/gh-other\tv1" }"#;
    c.tool("gh", &format!("#!/bin/sh\n[ \"$1\" = extension ] || exit 0\nexec awk '{list}'\n"));
    let before = c.of_home();
    c.passes([&c.with_bin(), &install(), "--dry-run"]);
    before.is(&c.of_home());
    c.lacks("gh stack isn't installed");
}

// --- The folder with the settings ---

#[test]
fn a_first_install_makes_the_folders() {
    let c = home();
    c.has_herdrs_skill();
    c.passes([&install()]);
    let (data, state) = (c.in_home(".config/heel"), c.in_home(".local/state/heel"));
    assert_eq!(link(format!("{data}/state")), state);
    assert!(Path::new(&state).is_dir());
    assert!(!c.text(format!("{data}/coordinator.md")).is_empty());
    c.passes(["test", "-x", &format!("{data}/dashboard/status-line.sh")]);
    // Not made here: a script of the user's that links a folder of theirs there would make the link inside it.
    c.is_gone(format!("{data}/projects"));
    no_link_is_dead(&c);
    nothing_is_left(&c, &install());
    // What scripts remember can be deleted.
    fs::remove_dir(&state).unwrap();
    c.passes([&c.in_home(".claude/skills/heel-settings/settings.sh"), "--shared", "set", "Review", "none"]);
    assert!(Path::new(&state).is_dir(), "the state's folder isn't made again");
}

/// Not each program that asks for the folder has the same XDG_CONFIG_HOME.
#[test]
fn xdg_config_home_counts_and_is_found_without_it() {
    let c = home();
    c.has_herdrs_skill();
    c.set("XDG_CONFIG_HOME", c.in_home("xdg"));
    c.set("XDG_STATE_HOME", c.in_home("xdg-state"));
    c.passes([&install()]);
    assert_eq!(link(c.in_home("xdg/heel/state")), c.in_home("xdg-state/heel"));
    assert_eq!(link(c.in_home(".config/heel")), c.in_home("xdg/heel"));
    let settings = c.in_home(".claude/skills/heel-settings/settings.sh");
    c.passes([&settings, "--shared", "set", "Review", "none"]);
    c.unset("XDG_CONFIG_HOME");
    c.unset("XDG_STATE_HOME");
    assert_eq!(value(&c, &settings, "--shared get Review"), "none");
    nothing_is_left(&c, &install());
}

/// And the other way round: a later program has one.
#[test]
fn installed_without_xdg_config_home_it_is_found_with_one() {
    let c = home();
    c.has_herdrs_skill();
    c.unset("XDG_CONFIG_HOME");
    c.passes([&install()]);
    let settings = c.in_home(".claude/skills/heel-settings/settings.sh");
    c.passes([&settings, "--shared", "set", "Review", "none"]);
    c.set("XDG_CONFIG_HOME", c.in_home("xdg"));
    assert_eq!(c.tells([&here("bin/installed.sh")]), c.in_home(".config/heel"));
    assert_eq!(value(&c, &settings, "--shared get Review"), "none");
    nothing_is_left(&c, &install());
    assert!(!c.has_file(c.in_home("xdg/heel")), "there are two now");
}

/// It would be another folder wherever a program runs.
#[test]
fn an_empty_or_relative_xdg_folder_doesnt_count() {
    let c = Check::new();
    let here_ = c.at("here");
    fs::create_dir(&here_).unwrap();
    c.cd(&here_);
    for (n, place) in ["", "conf", "./conf"].iter().enumerate() {
        // A new home each time: over an install, that one is found in any case.
        c.has_a_new_home(&format!("home.{n}"));
        c.set("XDG_CONFIG_HOME", *place);
        c.set("XDG_STATE_HOME", *place);
        c.has_herdrs_skill();
        assert_eq!(c.tells([&here("bin/installed.sh")]), c.in_home(".config/heel"));
        c.passes([&install()]);
        assert_eq!(link(c.in_home(".config/heel/state")), c.in_home(".local/state/heel"));
    }
    assert!(names(&here_).is_empty(), "{:?}", names(&here_));
}

#[test]
fn a_home_with_a_slash_at_its_end_works() {
    let c = home();
    c.has_herdrs_skill();
    c.unset("XDG_CONFIG_HOME");
    let with_slash = format!("HOME={}/", c.home().display());
    assert_eq!(c.tells([&with_slash, &here("bin/installed.sh")]), c.in_home(".config/heel"));
    c.passes([&with_slash, &install()]);
    assert_eq!(link(c.in_home(".config/heel/state")), c.in_home(".local/state/heel"));
    no_link_is_dead(&c);
    nothing_is_left(&c, &install());
}

/// As the tests set it, so that none of them gets at the user's own.
#[test]
fn nothing_is_installed_outside_of_heel_only_in() {
    let c = home();
    c.has_herdrs_skill();
    fs::create_dir(c.at("only")).unwrap();
    let before = c.of_home();
    for script in ["bin/installed.sh", "install.sh"] {
        c.exits(1, [&format!("HEEL_ONLY_IN={}", c.at("only")), &here(script)]);
        c.has(&format!("{} is outside {}", c.in_home(".config/heel"), c.at("only")));
    }
    let home = c.var("HOME");
    c.exits(1, [&format!("HEEL_ONLY_IN={home}"), &format!("XDG_STATE_HOME={}", c.at("real")), &install()]);
    c.has(&format!("{} is outside {home}", c.at("real/heel")));
    before.is(&c.of_home());
    c.is_gone("real");
}

/// The scripts are held to it by the tests of dashboard/src/installed.rs. Here it's the program with what is set around it.
#[test]
fn nor_does_the_program_leave_it() {
    let c = Check::new();
    let (real, only) = (c.at("real"), c.at("only"));
    fs::create_dir_all(c.at("real/.config/heel/state")).unwrap();
    fs::create_dir_all(c.at("only/.config/heel")).unwrap();
    let only_in = format!("HEEL_ONLY_IN={only}");
    let in_only = format!("HOME={only}");
    c.exits(1, [&format!("HOME={real}"), "XDG_CONFIG_HOME=", &only_in, program(), "theme"]);
    c.has(&format!("{real}/.config/heel is outside {only}"));
    c.exits(1, [&in_only, &format!("XDG_CONFIG_HOME={real}/.config"), &only_in, program(), "theme"]);
    c.has(&format!("is outside {only}"));
    links(format!("{real}/.config/heel/state"), format!("{only}/.config/heel/state"));
    let limits = r#"echo '{"rate_limits":{"five_hour":{"used_percentage":5}}}' | "$1" status-line"#;
    c.exits(1, [&in_only, "XDG_CONFIG_HOME=", &only_in, "bash", "-c", limits, "_", program()]);
    c.has(&format!("heel/state is outside {only}"));
    assert!(names(c.at("real/.config/heel/state")).is_empty());
    fs::remove_file(c.at("only/.config/heel/state")).unwrap();
    c.passes([&in_only, "XDG_CONFIG_HOME=", &only_in, program(), "theme"]);
    c.exits(1, ["HOME=", program(), "theme"]);
    c.has("HOME isn't set");
}

/// As in a repo with all of ~/.config, where that link should have been left out.
#[test]
fn a_state_from_another_machine_becomes_this_ones() {
    let c = home();
    c.has_herdrs_skill();
    let data = c.in_home(".config/heel");
    links("/home/of/another/.local/state/heel", format!("{data}/state"));
    links(c.at(""), format!("{data}/projects/projects"));
    c.passes([&install()]);
    assert_eq!(link(format!("{data}/state")), c.in_home(".local/state/heel"));
    assert!(Path::new(&data).join("state").is_dir(), "it leads nowhere");
    c.has(&format!("note     your link {data}/projects/projects is inside of projects/"));
}

#[test]
fn one_folder_for_both_is_no_link_into_itself() {
    let c = home();
    c.has_herdrs_skill();
    c.set("XDG_CONFIG_HOME", c.in_home("xdg"));
    c.set("XDG_STATE_HOME", c.in_home("xdg"));
    c.passes([&install()]);
    let state = c.home().join("xdg/heel/state");
    assert!(state.is_dir() && !state.is_symlink());
    nothing_is_left(&c, &install());
}

/// The user's own links, as into a repo with their dotfiles.
#[test]
fn their_links_stay_and_a_dead_one_is_said() {
    let c = home();
    c.has_herdrs_skill();
    let (data, theirs) = (c.in_home(".config/heel"), c.at("dotfiles/heel"));
    fs::create_dir_all(&theirs).unwrap();
    links(&theirs, &data);
    c.passes([&install()]);
    assert_eq!(link(&data), theirs);
    assert!(Path::new(&theirs).join("coordinator.md").is_symlink(), "{:?}", names(&theirs));
    nothing_is_left(&c, &install());
    fs::rename(c.at("dotfiles"), c.at("elsewhere")).unwrap();
    let before = c.of_home();
    c.exits(1, [&install()]);
    c.has(&format!("missing  {data} is a link to {theirs}, and that isn't there"));
    // Nor does a setting make a folder there, in the place of the real one.
    c.exits(1, [&settings(), "--shared", "set", "Review", "none"]);
    before.is(&c.of_home());
    c.is_gone("dotfiles");
    fs::rename(c.at("elsewhere"), c.at("dotfiles")).unwrap();
    nothing_is_left(&c, &install());
}

/// On a new machine, a script of the user's own that links their settings from a repo can run first, or Heel's install.
#[test]
fn their_own_script_can_run_before_the_install_or_after_it() {
    let c = Check::new();
    c.write("dotfiles/settings.md", "# All projects\n\n- Review: thorough\n");
    c.write("dotfiles/projects/app.md", "# app\n\n- Merge: me\n");
    let theirs = ["settings.md", "projects"].map(|name| (name, c.at(&format!("dotfiles/{name}"))));
    let before = Snapshot::of(c.at("dotfiles"));
    for order in ["before", "after"] {
        c.has_a_new_home(&format!("home.{order}"));
        c.has_herdrs_skill();
        let data = c.in_home(".config/heel");
        let script = || {
            fs::create_dir_all(&data).unwrap();
            theirs.iter().for_each(|(name, file)| drop(c.tells(["ln", "-sfn", file, &format!("{data}/{name}")])));
        };
        if order == "before" {
            script();
        }
        c.passes([&install()]);
        script();
        nothing_is_left(&c, &install());
        theirs.iter().for_each(|(name, file)| assert_eq!(link(format!("{data}/{name}")), *file, "{order}"));
        assert_eq!(value(&c, &settings(), "--project app get Review"), "thorough", "{order}");
        assert_eq!(value(&c, &settings(), "--project app get Merge"), "me", "{order}");
    }
    before.is(&Snapshot::of(c.at("dotfiles")));
}

// --- From before 0.4.0 ---

/// A home as an install from before 0.4.0 left it, with its settings in that folder of ~/.claude, from a clone at which this checkout is
/// checked out now. Its v0.4.0 is a stand-in, which says that it ran, and whose program has the name that it had then.
fn had_before(folder: &str) -> (Check, String) {
    let c = home();
    c.copies("origin");
    let commits = |message: &str, tag: &str| {
        c.git("origin", "add -A");
        c.git("origin", ["commit", "-qm", message]);
        c.git("origin", ["tag", tag]);
    };
    c.git("origin", "init -q");
    c.git("origin", "symbolic-ref HEAD refs/heads/main");
    fs::create_dir(c.at("new")).unwrap();
    fs::rename(c.at("origin/install.sh"), c.at("new/install.sh")).unwrap();
    fs::rename(c.at("origin/dashboard/binary.sh"), c.at("new/binary.sh")).unwrap();
    c.script("origin/install.sh", "#!/bin/bash\necho \"0.4.0 was here: $*\"\n");
    c.write("origin/dashboard/binary.sh", "program=dashboard/bin/heel-panes-0123456789ab\n");
    commits("Heel 0.4.0", "v0.4.0");
    fs::rename(c.at("new/install.sh"), c.at("origin/install.sh")).unwrap();
    fs::rename(c.at("new/binary.sh"), c.at("origin/dashboard/binary.sh")).unwrap();
    commits("Heel 0.5.0", "v0.5.0");
    c.git("", ["clone", "-q", &c.at("origin"), "heel"]);
    goes_to(&c, "v0.5.0");
    c.git("heel", "tag -d v0.4.0");
    c.has_herdrs_skill();
    let (clone, command) = (c.at("heel"), if folder == "herdr-coord" { "coordinator" } else { "coh" });
    links(format!("{clone}/roles/coordinator.md"), c.in_home(&format!(".claude/{folder}/coordinator.md")));
    links(format!("{clone}/bin/{command}"), c.in_home(&format!(".local/bin/{command}")));
    c.write(c.in_home(&format!(".claude/{folder}/projects/app.md")), "# app\n\n- Merge: me\n");
    c.publishes(&clone);
    (c, clone)
}

fn goes_to(c: &Check, tag: &str) {
    c.git("heel", ["checkout", "-q", "--detach", tag]);
}

/// The version that the clone is at.
fn at(c: &Check) -> String {
    c.git("heel", "describe --tags --exact-match")
}

#[test]
fn an_install_from_before_0_4_0_goes_there_first() {
    for folder in ["co-herdr", "herdr-coord"] {
        let (c, clone) = had_before(folder);
        let (install, before) = (format!("{clone}/install.sh"), c.of_home());
        c.passes([&install, "--dry-run"]);
        c.has("would check out v0.4.0 first");
        assert_eq!(at(&c), "v0.5.0");
        c.passes([&install]);
        c.has_all(&["version  v0.4.0 for now", "then run: heel update", "0.4.0 was here: "]);
        c.lacks("--main");
        assert_eq!(at(&c), "v0.4.0");
        before.is(&c.of_home());
        // Its `heel uninstall` would take another version's program for a file of the user's.
        assert!(!c.in_bin(&clone).split(' ').any(|name| name.starts_with("heel-")), "{}", c.in_bin(&clone));
    }
}

/// The command of before is gone with the version that its update has just got, so this can't wait for a program.
#[test]
fn from_before_0_4_0_it_needs_no_program() {
    let (c, clone) = had_before("co-herdr");
    let (install, before) = (format!("{clone}/install.sh"), c.of_home());
    fs::remove_dir_all(c.at("panes")).unwrap();
    c.set("HEEL_FETCH_PAUSE", "0");
    c.exits(1, [&install, "--dry-run"]);
    c.has("isn't published yet");
    assert_eq!(at(&c), "v0.5.0");
    c.passes([&install]);
    c.has_all(&["version  v0.4.0 for now", "then run: heel update", "0.4.0 was here: "]);
    c.lacks("--main");
    c.lacks("nothing was installed");
    assert_eq!(at(&c), "v0.4.0");
    before.is(&c.of_home());
    assert_eq!(c.in_bin(&clone), "");
    c.git("heel", "checkout -q main");
    c.passes([&install, "--main"]);
    c.has("then run: heel update --main");
    assert_eq!(at(&c), "v0.4.0");
    // Nor on a machine that never gets a ready-made one.
    goes_to(&c, "v0.5.0");
    c.tool("uname", PLAN9);
    c.passes([&c.with_bin(), &install]);
    c.has("0.4.0 was here: ");
    assert_eq!(at(&c), "v0.4.0");
    goes_to(&c, "v0.5.0");
    c.adds("heel/get.sh", "# mine");
    c.exits(1, [&install]);
    c.has_all(&[
        "missing  0.4.0",
        &format!("git -C {clone} checkout v0.4.0 && {install} && heel update"),
        "nothing was installed",
    ]);
    assert_eq!(at(&c), "v0.5.0");
    before.is(&c.of_home());
    c.git("heel", "checkout -q get.sh");
    on_no_branch(&c, &clone);
    in_another_repo(&c);
}

/// A commit of the user's that would only be in the reflog once the clone is at 0.4.0.
#[track_caller]
fn on_no_branch(c: &Check, clone: &str) {
    let (install, before) = (format!("{clone}/install.sh"), c.of_home());
    goes_to(c, "v0.5.0");
    c.git("heel", "commit -q --allow-empty -m mine");
    let mine = c.git("heel", "rev-parse HEAD");
    c.exits(1, [&install]);
    c.has("missing  0.4.0");
    c.has(&format!("has commits that are on no branch. Give them one first: git -C {clone} branch <name>"));
    assert_eq!(c.git("heel", "rev-parse HEAD"), mine);
    before.is(&c.of_home());
    c.git("heel", "branch mine");
    c.passes([&install]);
    c.has("0.4.0 was here: ");
    assert_eq!(at(c), "v0.4.0");
    assert_eq!(c.git("heel", "rev-parse mine"), mine);
    before.is(&c.of_home());
}

/// A copy that was unpacked in another project: git there would be that project's.
#[track_caller]
fn in_another_repo(c: &Check) {
    fs::create_dir(c.at("other")).unwrap();
    c.git("other", "init -q");
    let (copy, before) = (c.copies("other/heel"), c.of_home());
    c.exits(1, [&format!("{copy}/install.sh")]);
    c.has_all(&["missing  0.4.0", "Get Heel with git clone"]);
    c.lacks("checkout v0.4.0");
    before.is(&c.of_home());
}

/// Shortly before 0.4.0 main had the settings where they are now, and the old command.
#[test]
fn so_does_one_with_the_settings_in_the_new_place() {
    let (c, clone) = had_before("co-herdr");
    let install = format!("{clone}/install.sh");
    fs::create_dir_all(c.in_home(".config")).unwrap();
    fs::rename(c.in_home(".claude/co-herdr"), c.in_home(".config/heel")).unwrap();
    let before = c.of_home();
    c.passes([&install]);
    c.has_all(&["version  v0.4.0 for now", "0.4.0 was here: "]);
    assert_eq!(at(&c), "v0.4.0");
    before.is(&c.of_home());
    // With the new command 0.4.0 was here already, also while the old one is still there.
    links(format!("{clone}/bin/heel"), c.in_home(".local/bin/heel"));
    goes_to(&c, "v0.5.0");
    c.passes([&install, "--dry-run"]);
    c.lacks("v0.4.0");
    assert_eq!(at(&c), "v0.5.0");
    // Another program of that name is no Heel.
    fs::remove_file(c.in_home(".local/bin/heel")).unwrap();
    c.write("another/bin/coh", "");
    fs::remove_file(c.in_home(".local/bin/coh")).unwrap();
    links(c.at("another/bin/coh"), c.in_home(".local/bin/coh"));
    c.passes([&install, "--dry-run"]);
    c.lacks("v0.4.0");
    assert_eq!(at(&c), "v0.5.0");
}

#[test]
fn on_main_it_says_how_to_get_back_there() {
    let (c, clone) = had_before("co-herdr");
    c.git("heel", "checkout -q main");
    c.passes([&format!("{clone}/install.sh"), "--main"]);
    c.has("heel update --main");
    assert_eq!(at(&c), "v0.4.0");
}

#[test]
fn a_copy_that_is_no_clone_says_so() {
    let (c, _) = had_before("co-herdr");
    in_another_repo(&c);
}

#[test]
fn where_that_cant_be_it_says_what_to_do() {
    let (c, clone) = had_before("co-herdr");
    let (install, before) = (format!("{clone}/install.sh"), c.of_home());
    c.adds("heel/get.sh", "# mine");
    c.exits(1, [&install]);
    c.has_all(&["missing  0.4.0", &format!("git -C {clone} checkout v0.4.0 && {install} && heel update")]);
    assert_eq!(at(&c), "v0.5.0");
    before.is(&c.of_home());
    c.git("heel", "checkout -q get.sh");
    fs::rename(c.at("origin"), c.at("offline")).unwrap();
    c.exits(1, [&install]);
    c.has("missing  0.4.0");
    assert_eq!(at(&c), "v0.5.0");
    before.is(&c.of_home());
    fs::rename(c.at("offline"), c.at("origin")).unwrap();
    on_no_branch(&c, &clone);
}

// --- Settings files of an older Heel ---

#[track_caller]
fn has_line(c: &Check, file: &str, line: &str) {
    let text = c.text(file);
    assert!(text.lines().any(|one| one == line), "{file} lacks: {line}\n{text}");
}

#[test]
fn older_settings_files_are_tidied_up_once() {
    let c = home();
    c.has_herdrs_skill();
    let data = c.in_home(".config/heel");
    let (app, web) = (format!("{data}/projects/app.md"), format!("{data}/projects/my web.site.md"));
    c.write(&app, "# app\n\n- Review: skim\n- Merge: me\n- Setup: npm ci\n\n## Next up\n\n- Dark mode?\n");
    c.write(&web, "# my web.site\n\n- PRs: stacked\n- a rule\n");
    let old = [&app, &web].map(|file| c.text(file));
    dry_run(&c);
    c.has(&format!("would tidy up {app}"));
    c.passes([&install()]);
    c.has_all(&[&format!("tidied up {app}"), &format!("tidied up {web}")]);
    let merge = value(&c, &c.in_home(".claude/skills/heel-settings/settings.sh"), "--project app get Merge");
    assert_eq!(merge, "me");
    has_line(&c, &format!("{data}/projects/notes/app.md"), "- Dark mode?");
    has_line(&c, &format!("{data}/projects/notes/my web.site.md"), "- a rule");
    has_line(&c, &web, "- PRs: stacked");
    let backup = format!("{data}/backup/projects");
    assert_eq!(names(&backup), ["app.md", "my web.site.md"]);
    assert_eq!(names(&backup).iter().map(|name| c.text(format!("{backup}/{name}"))).collect::<Vec<_>>(), old);
    let before = c.of_home();
    c.passes([&install()]);
    c.lacks("tidied");
    before.is(&c.of_home());
}

#[test]
fn leads_keep_the_worker_model_after_an_update() {
    let c = home();
    c.has_herdrs_skill();
    let settings = c.in_home(".config/heel/settings.md");
    c.write(&settings, "# All projects\n\n- Worker model: opus\n");
    dry_run(&c);
    c.has(&format!("would set Lead model in {settings}"));
    c.passes([&install()]);
    c.has(&format!("{settings} has a line for leads too: - Lead model: opus"));
    has_line(&c, &settings, "- Lead model: opus");
    has_line(&c, &settings, "- Worker model: opus");
    c.passes([&install()]);
    c.lacks("Lead model");
}

/// herdr keeps the command of a lead for each of these files there.
fn herdr_has(c: &Check, folder: &str, settings: &[&str]) {
    let pane = |(n, file): (usize, &&str)| {
        let argv = format!(r#"["claude","--resume","1","--settings","{}"]"#, c.at(file));
        format!(r#""{n}":{{"agent_resume":{{"agent":"claude","argv":{argv}}}}}"#)
    };
    let panes: Vec<String> = settings.iter().enumerate().map(pane).collect();
    let text = format!(r#"{{"version":1,"workspaces":[{{"tabs":[{{"panes":{{{}}}}}]}}]}}"#, panes.join(","));
    c.write(c.in_home(&format!("{folder}/session.json")), text);
}

/// As an update from when Message color had fixed colors finds it: links to files that are gone from the clone.
#[test]
fn the_fixed_colors_are_taken_away() {
    let c = home();
    let clone = c.copies("heel");
    let name = Path::new(program()).file_name().expect("it has a name");
    fs::create_dir_all(c.at("heel/dashboard/bin")).unwrap();
    fs::copy(program(), Path::new(&clone).join("dashboard/bin").join(name)).unwrap();
    c.has_herdrs_skill();
    let (themes, data) = (c.in_home(".claude/themes"), c.in_home(".config/heel"));
    let theme = |color: &str| format!("{themes}/heel-{color}.json");
    for color in ["blue", "teal", "purple", "amber"] {
        for color in [color.to_owned(), format!("{color}-light")] {
            links(format!("{clone}/themes/heel-{color}.json"), theme(&color));
        }
    }
    // The user's own, one of them by such a name.
    let mine = "{\"name\": \"mine\"}\n";
    for color in ["amber", "purple"] {
        fs::remove_file(theme(color)).unwrap();
    }
    c.write(theme("amber"), mine);
    c.write(theme("green"), mine);
    c.write("heel-purple.json", mine);
    links(c.at("heel-purple.json"), theme("purple"));
    let (all, app) = (format!("{data}/settings.md"), format!("{data}/projects/app.md"));
    c.write(&all, "# All projects\n\n- Message color: teal-light\n- a rule\n");
    c.write(&app, "# app\n\n- Merge: me\n- Message color: blue\n  as I like it\n");
    // A lead has one, by the file that it was started with.
    c.write("fake/commands", format!("claude --settings {}\n", c.at("fix-x.settings.json")));
    c.write("fix-x.settings.json", "{\"theme\":\"custom:heel-blue-light\"}\n");
    // Two don't run, but herdr starts them again, the second in a session of herdr by a name. The file of a third is gone.
    herdr_has(&c, ".config/herdr", &["fix-y.settings.json", "gone.settings.json"]);
    c.write("fix-y.settings.json", "{\"theme\":\"custom:heel-teal\"}\n");
    herdr_has(&c, ".config/herdr/sessions/work", &["fix-z.settings.json"]);
    c.write("fix-z.settings.json", "{\"theme\":\"custom:heel-teal-light\"}\n");

    let install = format!("{clone}/install.sh");
    let there = || names(&themes).iter().map(|name| name[5..name.len() - 5].to_owned()).collect::<Vec<_>>().join(" ");
    let before = (Snapshot::of(&themes), Snapshot::of(&data));
    c.passes([&install, "--dry-run", "--main"]);
    c.has(&format!("would link {} -> heel-theme.json", theme("blue-light")));
    c.has("would remove Heel's themes");
    c.has(&format!("it would be theme in {all}, {app}"));
    before.0.is(&Snapshot::of(&themes));
    before.1.is(&Snapshot::of(&data));
    c.passes([&install, "--main"]);
    c.has(&format!("so it's theme in {all}, {app}. As it was: {data}/backup"));
    assert_eq!(there(), "amber blue-light green purple teal-light teal theme");
    for color in ["blue-light", "teal", "teal-light"] {
        assert_eq!(link(theme(color)), "heel-theme.json");
    }
    for color in ["amber", "blue-light", "green", "purple", "teal", "teal-light", "theme"] {
        let wanted = if ["amber", "green", "purple"].contains(&color) { "mine" } else { "Heel, as herdr's theme" };
        assert_eq!(c.tells(["jq", "-r", ".name", &theme(color)]), wanted, "{color}");
    }
    assert_eq!(c.text(&all), "# All projects\n\n- Message color: theme\n- a rule\n");
    assert_eq!(c.text(&app), "# app\n\n- Merge: me\n- Message color: theme\n  as I like it\n");
    assert_eq!(c.text(format!("{data}/backup/projects/app.md")), "# app\n\n- Merge: me\n- Message color: blue\n  as I like it\n");
    // Only once, and the link goes with the lead.
    c.passes([&install, "--main"]);
    c.lacks("Message color");
    c.lacks("heel-blue-light");
    fs::remove_file(c.at("fake/commands")).unwrap();
    c.passes([&install, "--main"]);
    c.has("removed  Heel's themes");
    assert_eq!(there(), "amber green purple teal-light teal theme");
    // In doubt they stay.
    c.write(c.in_home(".config/herdr/session.json"), "{\"half\n");
    c.passes([&install, "--main"]);
    c.lacks("themes");
    fs::remove_dir_all(c.in_home(".config/herdr")).unwrap();
    c.passes([&install, "--main"]);
    c.has("removed  Heel's themes");
    assert_eq!(there(), "amber green purple theme");
    c.passes([&install, "--main"]);
    c.lacks("themes");
}

#[test]
fn a_renamed_clone_takes_its_links_along() {
    let c = Check::new();
    let clone = c.copies("heel");
    c.publishes(&clone);
    c.has_herdrs_skill();
    c.write("heel/skills/old/SKILL.md", "old\n");
    c.passes([&format!("{clone}/install.sh")]);
    assert_eq!(c.text(c.in_home(".claude/skills/old/SKILL.md")), "old\n");
    fs::rename(&clone, c.at("herdr-heel")).unwrap();
    fs::rename(c.at("herdr-heel/skills/old"), c.at("gone")).unwrap(); // and a new version, without that one
    let install = c.at("herdr-heel/install.sh");
    c.passes([&install]);
    assert_eq!(link(c.in_home(".claude/skills/heel-watch")), c.at("herdr-heel/skills/heel-watch"));
    assert_eq!(link(c.in_home(".config/heel/dashboard")), c.at("herdr-heel/dashboard"));
    no_link_is_dead(&c);
    nothing_is_left(&c, &install);
}
