//! release/release.sh: which tags may become a release, and its notes. gh is a stand-in, so nothing is published.

use crate::check::{root, Check};
use std::fs;

fn released(c: &Check, tag: &str) {
    c.fake("releases", &format!(r#"{{"tagName": "{tag}", "isDraft": false, "isPrerelease": {}}}"#, tag.starts_with("panes-")));
}

/// A pull request merged into main, as GitHub's merge button does.
fn merge(c: &Check, number: u32, title: &str) {
    c.passes(format!("git switch -q -c topic-{number}"));
    c.passes(format!("git commit -q --allow-empty -m 'wip: a step of {number}'"));
    c.passes("git switch -q main");
    let subject = format!("Merge pull request #{number} from someone/feat/topic-{number}");
    c.passes(["git", "merge", "-q", "--no-ff", "-m", &subject, "-m", title, &format!("topic-{number}")]);
}

fn direct(c: &Check, title: &str) {
    c.passes(["git", "commit", "-q", "--allow-empty", "-m", title]);
}

fn push(c: &Check) {
    c.passes("git push -q origin main");
}

/// What the plugin's manifest says from then on.
fn version(c: &Check, version: &str) {
    c.write(c.repo.join("herdr-plugin.toml"), format!("id = \"x\"\nversion = \"{version}\"\nmin_herdr_version = \"9.9.9\"\n"));
    c.passes("git add herdr-plugin.toml");
    direct(c, &format!("chore: {version}"));
    push(c);
}

/// What this checkout's program is named after.
fn key(c: &Check) -> String {
    c.asks(["bash", "-c", "source \"$1/dashboard/binary.sh\"; echo \"$program_key\"", "_", &root().to_string_lossy()])
}

#[test]
fn only_a_version_is_taken() {
    let c = Check::new();
    for tag in ["v1", "v1.2", "0.1.0", "v0.1.0-rc.1", "v01.0.0", "v1.2.3.4", "vnext", "v1.2.3 ", "panes-abc", "v+1.0.0"] {
        c.run(["git", "tag", tag]);
        c.exits(1, ["tools", "release", "check", tag]);
        c.has(&format!("release: {tag} isn't a version: it must be like v0.1.0"));
    }
    version(&c, "0.1.0");
    c.passes("git tag v0.1.0");
    c.passes("tools release check v0.1.0");
    c.has("after no release yet");
    c.exits(1, "tools release check v0.2.0");
    c.has("there is no tag v0.2.0");
}

#[test]
fn only_a_commit_of_main_is_taken() {
    let c = Check::new();
    c.passes("git switch -q -c feat/other");
    direct(&c, "feat: not merged");
    c.passes("git tag v0.1.0");
    c.exits(1, "tools release check v0.1.0");
    c.has("isn't on main");
    // Not one from inside a merged branch either.
    c.passes("git switch -q main");
    merge(&c, 1, "feat: one");
    push(&c);
    c.passes("git tag v0.1.1 topic-1");
    c.exits(1, "tools release check v0.1.1");
    c.has("isn't on main");
    // An annotated tag, on a commit that main has moved on from.
    version(&c, "0.1.2");
    c.passes("git tag -a -m 'a version' v0.1.2");
    direct(&c, "fix: later");
    push(&c);
    c.passes("tools release check v0.1.2");
}

#[test]
fn only_a_higher_version_is_taken() {
    let c = Check::new();
    for tag in ["v0.9.0", "v0.10.0", "v0.2.0", "panes-0123456789ab"] {
        released(&c, tag);
    }
    c.fake("releases", r#"{"tagName": "v3.0.0", "isDraft": true, "isPrerelease": false}"#);
    c.fake("releases", r#"{"tagName": "v3.0.0-rc.1", "isDraft": false, "isPrerelease": true}"#);
    for tag in ["v0.9.1", "v0.10.0", "v0.10.1", "v1.0.0"] {
        version(&c, &tag[1..]);
        c.passes(["git", "tag", tag]);
    }
    c.exits(1, "tools release check v0.9.1");
    c.has("higher than the last release, v0.10.0");
    c.exits(1, "tools release check v0.10.0");
    c.has("released already");
    c.passes("tools release check v0.10.1");
    c.passes("tools release check v1.0.0");
    c.write("fake/gh-down", "");
    c.exits(1, "tools release check v1.0.0");
    c.has("couldn't ask GitHub");
    c.exits(1, "tools release notes v1.0.0");
}

/// herdr's marketplace shows the manifest's version, and so does herdr.
#[test]
fn only_the_plugins_version_is_taken() {
    let c = Check::new();
    c.passes("git tag v0.1.0");
    c.exits(1, "tools release check v0.1.0");
    c.has("herdr-plugin.toml says version nothing");
    version(&c, "0.1.0");
    c.passes("git tag v0.1.1");
    c.exits(1, "tools release check v0.1.1");
    c.has("says version 0.1.0 at");
    c.has("change it to 0.1.1 on main first");
}

#[test]
fn notes_are_grouped_with_their_pull_requests() {
    let c = Check::new();
    merge(&c, 1, "feat: before");
    c.passes("git tag v0.1.0");
    released(&c, "v0.1.0");
    merge(&c, 2, "feat: the first new thing");
    merge(&c, 3, "fix(panes): start-lead.sh finds <name>");
    merge(&c, 4, "docs: a better README");
    merge(&c, 5, "No type at all");
    merge(&c, 6, "feat!: a new name");
    direct(&c, "fix: squashed (#7)");
    direct(&c, "feat: straight to main");
    let straight = c.short("HEAD");
    c.passes("git tag v0.2.0"); // its checks failed: no release, so what it has is still new
    merge(&c, 8, "");
    c.passes("tools release notes v0.3.0");
    let (out, repo) = (c.out(), "https://github.com/eozsahin1993/herdr-heel");
    let changes = format!(
        "## Added

- Straight to main ({straight})
- **Breaking:** A new name (#6)
- The first new thing (#2)

## Fixed

- Squashed (#7)
- start-lead.sh finds \\<name> (#3)

## Other

- feat/topic-8 (#8)
- No type at all (#5)
- A better README (#4)

"
    );
    let key = key(&c);
    let get_it = format!(
        "## Get it

To update, in a terminal: `heel update`. New here? See [how to install it]({repo}/blob/v0.3.0/README.md#install).

Heel's program comes by itself. This version's is [panes-{key}]({repo}/releases/tag/panes-{key}).

Every change: [v0.1.0 to v0.3.0]({repo}/compare/v0.1.0...v0.3.0)"
    );
    assert_eq!(out, format!("{changes}{get_it}"));

    // What it's about in short comes first, once a file says it. The list is there to open.
    c.write(c.repo.join("release/v0.3.0.md"), "\nHeel does this now.\n\n## What's new\n\n- **It's `new`**, <b>and</b> bold.\n\n");
    c.passes("tools release notes v0.3.0"); // what isn't committed says nothing
    assert_eq!(c.out(), out);
    c.passes("git add release");
    c.passes("git commit -q --amend --no-edit");
    c.passes("tools release notes v0.3.0");
    let about = "Heel does this now.\n\n## What's new\n\n- **It's `new`**, <b>and</b> bold.\n\n";
    assert_eq!(
        c.out(),
        format!("{about}{get_it}\n\n<details>\n<summary>All changes, by pull request</summary>\n\n{changes}</details>")
    );
    c.passes("tools release notes v0.3.1"); // it's of that version alone
    assert!(c.out().starts_with("## Added"), "{}", c.out());
}

#[test]
fn a_hyphenated_word_gets_a_capital_and_a_name_does_not() {
    let c = Check::new();
    for (n, title) in ["feat: per-project settings", "feat: read-only, for now", "feat: heel-watch waits", "feat: Heel on Linux"]
        .iter()
        .enumerate()
    {
        merge(&c, n as u32 + 1, title);
    }
    c.passes("tools release notes v0.1.0");
    for line in ["- Per-project settings (#1)", "- Read-only, for now (#2)", "- heel-watch waits (#3)", "- Heel on Linux (#4)"] {
        c.has(line);
    }
}

#[test]
fn the_links_lead_where_they_say() {
    let c = Check::new();
    merge(&c, 1, "feat: one");
    c.passes("tools release notes v0.1.0");
    c.has("(https://herdr.dev/tui/)"); // its front page is another program
    let out = c.out();
    let part =
        out.split("README.md#").nth(1).and_then(|rest| rest.split(')').next()).expect("there is a link to a part of the README");
    let readme = fs::read_to_string(root().join("README.md")).expect("it's there");
    let parts = readme.lines().filter_map(|line| line.strip_prefix("## ")).map(|title| title.to_lowercase().replace(' ', "-"));
    assert!(parts.into_iter().any(|one| one == part), "the README has no part #{part}");
}

/// Nobody is notified by a name in a title, and code stays as it was written.
#[test]
fn names_in_a_title_are_harmless() {
    let c = Check::new();
    for (n, title) in [
        "feat: thanks @someone and @org/team",
        "fix: `@types/node` and `<name>`, by @someone for <name>",
        "docs: one ` and @someone",
        "docs: ` @someone ``",
        r"docs: \`@someone\`",
    ]
    .iter()
    .enumerate()
    {
        merge(&c, n as u32 + 1, title);
    }
    direct(&c, "feat: @someone, straight to main");
    c.passes("tools release notes v0.1.0");
    for line in [
        "- Thanks @&#8203;someone and @&#8203;org/team (#1)",
        r"- `@types/node` and `<name>`, by @&#8203;someone for \<name> (#2)",
        "- One ` and @&#8203;someone (#3)",
        "- ` @&#8203;someone `` (#4)",
        r"- \`@&#8203;someone\` (#5)",
        "- @&#8203;someone, straight to main (",
    ] {
        c.has(line);
    }
}

#[test]
fn the_first_release_covers_everything() {
    let c = Check::new();
    merge(&c, 1, "feat!: one");
    merge(&c, 2, "fix: two");
    c.passes("tools release notes v0.1.0");
    assert!(c.out().starts_with("The first version of Heel. "), "{}", c.out());
    c.has("- One (#1)");
    c.lacks("Breaking");
    c.has("- Two (#2)");
    c.has("/commits/v0.1.0");
}

#[test]
fn nothing_new_is_no_release() {
    let c = Check::new();
    c.passes("git tag v0.1.0");
    released(&c, "v0.1.0");
    c.exits(1, "tools release notes v0.1.1");
    c.has("nothing was merged since v0.1.0");
    c.exits(1, "tools release notes v0.1.1 nowhere");
    c.has("there is no commit nowhere here");
    // Of a clone without that tag it can't tell.
    released(&c, "v0.2.0");
    c.exits(1, "tools release notes v0.3.0");
    c.has("the tag of the last release, v0.2.0, isn't here: git fetch --tags");
}

#[test]
fn publishing_creates_the_release() {
    let c = Check::new();
    version(&c, "0.1.0");
    c.write(c.repo.join("release/v0.1.0.md"), "What it's about.\n");
    c.passes("git add release");
    merge(&c, 1, "feat: one");
    direct(&c, "docs: what it's about");
    push(&c);
    c.passes("git tag v0.1.0");
    c.write("fake/remote-commit", format!("{}\n", c.commit("HEAD")));
    // Not without its program.
    let key = key(&c);
    c.exits(1, "HEEL_PANES_TRIES=1 tools release publish v0.1.0");
    c.has(&format!("panes-{key}, isn't published"));
    released(&c, &format!("panes-{key}"));
    c.passes("tools release publish v0.1.0");
    c.called("gh release create v0.1.0 --verify-tag --latest --title Heel 0.1.0");
    let created = c.text("fake/created");
    assert!(created.contains("\nWhat it's about.\n") && created.contains("\n- One (#1)\n"), "the notes aren't in it: {created}");
}

#[test]
fn a_tag_that_moved_is_not_published() {
    let c = Check::new();
    version(&c, "0.1.0");
    merge(&c, 1, "feat: one");
    push(&c);
    c.passes("git tag v0.1.0");
    released(&c, &format!("panes-{}", key(&c)));
    c.write("fake/remote-commit", "0000\n");
    c.exits(1, "tools release publish v0.1.0");
    c.has("was moved");
    direct(&c, "feat: two");
    push(&c);
    c.exits(1, "tools release publish v0.1.0");
    c.has("isn't what is checked out");
    c.not_called("gh release create");
}

#[test]
fn both_mac_programs_must_start() {
    let c = Check::new();
    c.script("bin/uname", "#!/bin/sh\necho \"${OS:-Darwin arm64}\"\n");
    c.set("PATH", format!("{}:{}", c.at("bin"), c.asks("sh -c 'echo \"$PATH\"'")));
    let release = format!("panes-{}", key(&c));
    released(&c, &release);
    let programs = ["arm64", "x86_64"].map(|kind| (kind, format!("fake/programs/heel-macos-{kind}")));
    for (kind, program) in &programs {
        c.write(program, format!("#!/bin/sh\necho \"{kind} $1\" >>\"$FAKE/started\"\n"));
    }
    let sums = || {
        c.cd(c.at("fake/programs"));
        let sums = c.asks("shasum -a 256 heel-macos-arm64 heel-macos-x86_64");
        c.write("fake/programs/SHA256SUMS", format!("{sums}\n"));
        c.cd(&c.repo);
    };
    sums();
    c.passes("tools release start");
    c.has("heel-macos-arm64 starts\nheel-macos-x86_64 starts");
    assert_eq!(c.text("fake/started"), "arm64 theme\nx86_64 theme\n");
    // One that is signed wrong is killed as it starts.
    c.write(&programs[1].1, "#!/bin/sh\nkill -9 $$\n");
    c.exits(1, "tools release start");
    c.has("heel-macos-x86_64 of ");
    c.has("isn't the one that was built");
    sums();
    c.exits(1, "tools release start");
    c.has(&format!("heel-macos-x86_64 of {release} doesn't start"));
    c.exits(1, "OS='Linux x86_64' tools release start");
    c.has("needs a Mac");
}

/// By its old path, from any folder, with its words and its exit status.
#[test]
fn the_script_does_the_same() {
    let c = Check::new();
    merge(&c, 1, "feat: one");
    let script = root().join("release/release.sh").to_string_lossy().into_owned();
    c.passes([&script, "notes", "v0.1.0"]);
    let by_script = c.out();
    c.passes("tools release notes v0.1.0");
    assert_eq!(by_script, c.out());
    c.exits(2, [script.as_str()]);
    // Its usage is what its first lines say.
    let text = fs::read_to_string(&script).expect("it's there");
    let usage: Vec<&str> = text.lines().filter_map(|line| line.strip_prefix("#   ")).map(|line| line.trim_end()).collect();
    assert_eq!(c.out(), usage.join("\n"));
}
