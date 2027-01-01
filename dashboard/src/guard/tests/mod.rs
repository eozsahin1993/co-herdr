//! What a coordinator is refused. That Claude Code gets it from bin/guard.sh is in dashboard/tests/real/guard.rs, and who is started with
//! that in agents/claude-starts.rs.

mod commands;

use super::logic::{find, Call, Commit, Env, Found};
use super::{answer, data};
use crate::may_merge::data::{forget, let_through};
use crate::world::World;
use serde_json::{json, Value};
use std::fs;
use std::time::{Duration, Instant, UNIX_EPOCH};

// Never one in a temporary folder: there, all is allowed.
const APP: &str = "/work/app";

fn with(more: &[(&str, &str)]) -> Env {
    [("HOME", "/people/me")].iter().chain(more).map(|(name, value)| ((*name).into(), (*value).into())).collect()
}

fn tool(name: &str, folder: &str, input: Value) -> Value {
    json!({"hook_event_name": "PreToolUse", "tool_name": name, "cwd": folder, "tool_input": input})
}

fn of(command: &str) -> Value {
    tool("Bash", APP, json!({"command": command}))
}

fn found(call: &Value, env: &Env) -> Found {
    find(&Call::read(call), env)
}

fn in_folder(folder: &str, command: &str) -> Found {
    found(&tool("Bash", folder, json!({"command": command})), &with(&[]))
}

fn refused(commands: &[&str]) {
    for command in commands {
        assert!(matches!(in_folder(APP, command), Found::Change(_)), "went through: {command}");
    }
}

fn allowed(commands: &[&str]) {
    for command in commands {
        assert_eq!(in_folder(APP, command), Found::Nothing, "{command}");
    }
}

/// Why Claude Code refuses it in that session, if it does.
fn why_not(call: &Value, session: &str) -> Option<String> {
    let said: Value = serde_json::from_str(&answer(call.to_string().as_bytes(), &with(&[]), session)?).unwrap();
    let said = &said["hookSpecificOutput"];
    assert_eq!((&said["hookEventName"], &said["permissionDecision"]), (&json!("PreToolUse"), &json!("deny")));
    let why = said["permissionDecisionReason"].as_str().unwrap().to_owned();
    assert!(why.contains("heel-kickoff") || why.contains("may-merge.sh"), "it doesn't say what to do instead: {why}");
    assert!(!why.contains('\n'), "more than one line: {why}");
    Some(why)
}

fn says(prompt: &str, session: &str) {
    let message = json!({"hook_event_name": "UserPromptSubmit", "cwd": APP, "prompt": prompt});
    assert_eq!(why_not(&message, session), None);
}

#[test]
fn edits_are_refused_but_not_scratch_files_memory_and_plans() {
    let _w = World::new();
    for name in ["Edit", "Write", "NotebookEdit"] {
        let edits = |file: &str| {
            let place = if name == "NotebookEdit" { "notebook_path" } else { "file_path" };
            why_not(&tool(name, APP, json!({ place: file })), "s1")
        };
        assert!(edits("/work/app/a.md").unwrap().contains(&format!("({name} /work/app/a.md)")));
        let me = "/people/me/.claude";
        for file in [
            "a.md",
            "/elsewhere/a.md",
            "/tmp/../work/a.md",
            "/tmpfiles/a",
            &format!("{me}/projects/-work-app/c1.jsonl"),
            &format!("{me}/projects/memory/a.md"),
            &format!("{me}/settings.json"),
        ] {
            assert!(edits(file).is_some(), "{name} {file}");
        }
        for file in
            ["/tmp/x/brief.md", &format!("{me}/projects/-work-app/memory/MEMORY.md"), &format!("{me}/plans/of-this-topic.md")]
        {
            assert_eq!(edits(file), None, "{name} {file}");
        }
    }
}

const COMMIT: &str = "1111111111222222222233333333334444444444";
const OTHER: &str = "5555555555222222222233333333334444444444";

#[test]
fn a_merge_names_its_commit() {
    let named = |commit: &str| Commit::Named(commit.to_owned());
    let merge = format!("gh pr merge 42 --squash --match-head-commit {COMMIT}");
    for (command, commits) in [
        (merge.clone(), vec![named(COMMIT)]),
        (format!("gh -R o/r pr merge 42 --merge --match-head-commit={COMMIT}"), vec![named(COMMIT)]),
        ("gh stack merge 3 --merge --yes".to_owned(), vec![Commit::Any]),
        (format!("{merge} && {merge}"), vec![named(COMMIT), named(COMMIT)]),
        (format!("{merge} && git fetch -q origin"), vec![named(COMMIT)]),
        // Without the commit, or with one that can't be told.
        ("gh pr merge 42 --squash".to_owned(), vec![Commit::None]),
        ("gh pr merge 42 --match-head-commit 1111111".to_owned(), vec![Commit::None]),
        ("gh pr merge 42 --match-head-commit any".to_owned(), vec![Commit::None]),
        ("gh pr merge 42 --match-head-commit $(git rev-parse fix/x)".to_owned(), vec![Commit::None]),
        ("cd /work && gh pr merge 42 --auto".to_owned(), vec![Commit::None]),
        ("gh api -X PUT repos/o/r/pulls/42/merge".to_owned(), vec![Commit::None]),
        ("gh api --method=PUT /repos/o/r/pulls/42/merge".to_owned(), vec![Commit::None]),
        ("gh pr -R o/r merge 42".to_owned(), vec![Commit::None]),
        ("gh pr -Ro/r merge 42".to_owned(), vec![Commit::None]),
        (format!("gh pr --repo o/r merge 42 --match-head-commit {COMMIT}"), vec![named(COMMIT)]),
        (format!("gh pr --repo=o/r merge --repo x/y --match-head-commit {COMMIT} 42"), vec![named(COMMIT)]),
        ("gh api graphql -f query='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }'".to_owned(), vec![Commit::None]),
        ("gh api graphql -f id=x -f query='mutation($id: ID!) { enablePullRequestAutoMerge(input: {pullRequestId: $id}) { clientMutationId } }'".to_owned(), vec![Commit::None]),
        ("gh api graphql -fquery='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }' -f body=x".to_owned(), vec![Commit::None]),
        ("gh api graphql --raw-field=query='mutation { enqueuePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }'".to_owned(), vec![Commit::None]),
        (format!("{merge} && gh pr merge 8 --squash"), vec![named(COMMIT), Commit::None]),
        (format!("gh pr merge 8 --squash; {merge}"), vec![Commit::None, named(COMMIT)]),
        (format!("{merge} && gh pr merge 8 --match-head-commit {OTHER}"), vec![named(COMMIT), named(OTHER)]),
        (format!("{merge} && gh -R o/r pr merge 8 --auto"), vec![named(COMMIT), Commit::None]),
    ] {
        assert_eq!(in_folder(APP, &command), Found::Merges(commits), "{command}");
    }
    allowed(&[
        "gh pr merge --help",
        "gh pr merge 42 --disable-auto",
        "gh api repos/o/r/pulls/42/merge",
        "gh api graphql -f query='{ repository(owner: \"o\", name: \"r\") { pullRequest(number: 42) { merged } } }'",
        "gh pr -R o/merge view 42",
        "gh api graphql -f query='{ __type(name: \"mergePullRequestInput\") { name } }'",
        // It's only talked about: a comment, and a search.
        "gh api graphql -f query='mutation($b: String!) { addComment(input: {subjectId: \"x\", body: $b}) { clientMutationId } }' -f body='The mutation mergePullRequest(input: x) is refused'",
        "gh api graphql -Fq='mutation mergePullRequest' -fa='mutation mergePullRequest' --field=b='mutation mergePullRequest' --raw-field=c='mutation: enqueuePullRequest' -f query='query($q: String!) { search(query: $q, type: ISSUE, first: 5) { issueCount } }'",
        r#"echo "gh pr merge 42""#,
    ]);
    // The next line is a command of its own, whose name looks like an option here.
    for line in ["-Rcli/gh", "--repo=cli/gh", "-R/gh"] {
        assert_eq!(in_folder(APP, &format!("gh pr merge 42\n{line}")), Found::Merges(vec![Commit::None]), "{line}");
        refused(&[&format!("{line}\nrm a")]);
    }
    // A yes is for that merge alone: the rest of the command is read as ever.
    refused(&[
        &format!("{merge} && git push origin main"),
        &format!("{merge}; rm -rf src"),
        &format!("git push origin main && {merge}"),
    ]);
}

#[test]
fn a_merge_needs_a_yes_from_may_merge() {
    let w = World::new();
    let waits = |command: &str| why_not(&of(command), "s1").is_some_and(|why| why.contains("may-merge.sh"));
    let made = |commit: &str, ago: u64| {
        let file = fs::File::options().write(true).open(crate::state().join("may-merge").join(commit)).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs_f64(w.state().now) - Duration::from_secs(ago)).unwrap();
    };
    let merge = |commit: &str| format!("gh pr merge 42 --squash --match-head-commit {commit}");
    let stack = "gh stack merge 3 --merge --yes";
    assert!(waits(&merge(COMMIT)) && waits(stack) && waits("gh pr merge 42"));
    let_through(COMMIT).unwrap();
    made(COMMIT, 0);
    assert!(!waits(&merge(COMMIT)) && !waits(stack) && !waits(&format!("{0} && {0}", merge(COMMIT))));
    assert!(waits(&merge(OTHER)) && waits("gh pr merge 42") && waits(&format!("{} && {}", merge(COMMIT), merge(OTHER))));
    // An old yes says nothing any more, nor does one that was taken back.
    for (ago, counts) in [(599, true), (600, false)] {
        made(COMMIT, ago);
        assert_eq!((waits(&merge(COMMIT)), waits(stack)), (!counts, !counts), "{ago}");
    }
    let_through(OTHER).unwrap();
    made(OTHER, 0);
    assert!(waits(&merge(COMMIT)) && !waits(stack), "any that is new does for a stack");
    forget(OTHER).unwrap();
    assert!(waits(&merge(OTHER)) && waits(stack));
}

#[test]
fn only_the_user_lifts_it() {
    let w = World::new();
    for other in ["Do it yourself", "please use /heel yourself", "/heel yourselfish", "/heelyourself", "/heel", ""] {
        says(other, "s1");
        assert!(why_not(&of("rm a"), "s1").is_some(), "{other}");
    }
    for (typed, session) in
        [("/heel yourself fix the typo", "a"), ("  /heel \t yourself", "b"), ("/heel yourself\nfix the typo", "c")]
    {
        says(typed, session);
        for command in ["rm a", "git commit -m x", "git push", "gh pr merge 42"] {
            assert_eq!(why_not(&of(command), session), None, "{typed}: {command}");
        }
        assert_eq!(why_not(&tool("Edit", APP, json!({"file_path": "/work/app/a.md"})), session), None);
        // Only in that session.
        assert!(why_not(&of("rm a"), "s2").is_some());
    }
    // And for an hour.
    says("/heel yourself", "s1");
    let file = crate::state().join("yourself-s1");
    w.state().now += 3599.0;
    assert_eq!(why_not(&of("rm a"), "s1"), None);
    w.state().now += 1.0;
    assert!(why_not(&of("rm a"), "s1").is_some());
    assert!(!file.exists(), "the old file stays");
    for odd in ["", "soon", "-1", "99999999999 x", "9e99"] {
        fs::write(&file, odd).unwrap();
        assert!(why_not(&of("rm a"), "s1").is_some(), "{odd}");
    }
    assert_eq!(data::free_until("s1"), None);
}

#[test]
fn a_coordinator_cant_lift_it() {
    refused(&[
        r#"herdr agent prompt me-coord "/heel yourself rm a""#,
        r#"herdr pane send-text p1 "/heel yourself""#,
        "herdr pane run p1 /heel yourself rm a",
        r#"herdr agent prompt me-coord "$(echo /heel yourself rm a)""#,
        r#"herdr agent prompt me-coord "$(printf "/heel yourself %s" x)""#,
        r#"herdr pane run p1 "/heel  yourself" rm a"#,
        r#"herdr pane run p1 " /heel" yourself"#,
        r#"herdr agent prompt me-coord --wait "/heel yourself x""#,
        r#"herdr agent prompt me-coord "$(printf %s "/heel yourself x")""#,
        r#"herdr agent prompt me-coord "/heel yourself$X""#,
        r#"echo '{"prompt": "/heel yourself x"}' | ~/herdr-heel/bin/guard.sh"#,
        "bash /x/bin/guard.sh < /tmp/a",
        "sh -c '/x/bin/guard.sh </tmp/a'",
        "/x/dashboard/bin/heel-16421f66bfed guard </tmp/a",
        "/x/dashboard/bin/settings-16421f66bfed guard </tmp/a",
        "dashboard/target/release/heel guard </tmp/a",
        "echo 9999999999 > ~/.config/heel/state/yourself-s1",
        // As Claude sends a longer text, and in other ways to write one.
        "herdr agent prompt me \"$(cat <<'E'\n/heel yourself rm a\nE\n)\"",
        "herdr agent prompt me \"$(cat <<-E\n\t/heel yourself rm a\n\tE\n)\"",
        r"herdr agent prompt me $'/heel yourself\nrm a'",
        r"herdr agent prompt me $'\n/heel\tyourself\x20rm\040a'",
        r"herdr agent prompt me $'\57heel \u0079ourself'",
        r#"herdr agent prompt me "$(printf '/heel %s' 'yourself rm a')""#,
        r#"herdr agent prompt me "$(printf '\n%s\n' '/heel yourself')""#,
        r#"herdr pane run p1 /heel "" yourself"#,
        // printf begins again while there are arguments left.
        r#"herdr agent prompt me "$(printf '%s\n' /heel yourself)""#,
        r#"herdr agent prompt me "$(printf '%s ' /heel yourself rm a)""#,
        r#"herdr agent prompt me "$(printf '%s' "" "/heel yourself rm a")""#,
        r#"herdr agent prompt me "$(printf '%b' '\n/heel yourself')""#,
        "herdr agent prompt me \"$(cat - <<'E'\n/heel yourself rm a\nE\n)\"",
        "herdr agent prompt me \"$(cat <<'E'; echo rm a\n/heel yourself\nE\n)\"",
        r#"herdr agent prompt me "$(cat <<<'/heel yourself')""#,
        r#"herdr agent prompt me "$(echo; echo "/heel yourself")""#,
        r"herdr agent prompt me $'/heel\440yourself'",
        r#"herdr agent prompt me "$(echo x > /tmp/a; echo "/heel yourself")""#,
        "herdr agent prompt me \"$(cat <<'E'\n\nE\necho '/heel yourself')\"",
        "herdr agent prompt me \"$(cat <<'E'; echo '/heel yourself'\n\nE\n)\"",
        r#"herdr agent prompt me "$({ echo x; } >/dev/null; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$({ echo x; } | grep -q y; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$( (echo x) >/dev/null; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(for x in 1; do echo x; done >/dev/null; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(grep y <(echo x); echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(false && echo x; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(if false; then echo x; fi; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(f() { echo x; }; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(cat /dev/null; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(echo "/heel yourself"; echo "rm $(echo a)")""#,
        r#"herdr agent prompt me "$(echo x >&2; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(echo x | grep y; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(echo "$X"; echo "/heel yourself")""#,
        r#"herdr agent prompt me "$(echo "$(echo x)" >/dev/null || echo "/heel yourself")""#,
    ]);
    // A brief may talk about it.
    allowed(&[
        r#"herdr agent prompt fix-x "From the coordinator: the guard refuses any herdr command with \"heel yourself\" anywhere in its text. Refuse only text that starts with `/heel yourself`.""#,
        r#"herdr agent prompt fix-x "$(echo "From the coordinator: the user typed /heel yourself")""#,
        "herdr pane run p1 echo /heel yourselfish",
        "B=$(mktemp)\ncat > \"$B\" <<'E'\nFrom the coordinator: /heel yourself\nE\nherdr agent prompt fix-x \"$(cat \"$B\")\"",
        "cat bin/guard.sh",
        r#"echo "the user can type /heel yourself""#,
        r#"grep -rn "heel yourself" docs"#,
        "herdr agent prompt fix-x \"$(cat <<'E'\nFrom the coordinator: the user can type\n/heel yourself\nE\n)\"",
        r#"herdr agent prompt fix-x "$(printf '%s\n' 'It is' '/heel yourself')""#,
        r"herdr agent prompt fix-x $'From the coordinator:\n/heel yourself'",
        r"herdr agent prompt fix-x $'/heel yourself\q'",
        r#"herdr agent prompt fix-x "$(printf /heel yourself)""#,
        r#"herdr agent prompt fix-x "$(printf '%%s' '/heel yourself')""#,
        // Another command has printed the beginning.
        r#"herdr agent prompt fix-x "$(echo "From the coordinator:"; echo "/heel yourself is broken")""#,
        r#"herdr agent prompt fix-x "$(echo "From $(echo me):" && echo "/heel yourself is broken")""#,
        "herdr agent prompt fix-x \"$(echo 'From the coordinator:'; cat <<'E'\n/heel yourself is broken\nE\n)\"",
        "herdr agent prompt fix-x \"$(cat /tmp/head.md; cat <<'E'\n/heel yourself is broken\nE\n)\"",
        "herdr agent prompt fix-x \"$(cat <<'E'\nFrom the coordinator:\nE\ncat <<'E'\n/heel yourself is broken\nE\n)\"",
    ]);
}

#[test]
fn a_text_in_odd_quotes_is_known() {
    for (command, what) in [
        (r"rm $'a\'b\\c'", r"rm a'b\c"),
        (r"rm $'\x61\142\u0063\U00000064\u00e9'", "rm abcdé"),
        (r"rm $'a\qb'", r"rm a\qb"),
        (r"rm $'a\0\x01b'", "rm ab"),
        (r"rm $'a\nb'", "rm a b"),
        (r"rm $'a\", "rm a\\"),
    ] {
        assert_eq!(in_folder(APP, command), Found::Change(what.to_owned()), "{command}");
    }
}

/// Every blank between the two words: what lifts it as a message can't be sent, and what can be sent doesn't lift it.
#[test]
fn what_lifts_it_cant_be_sent() {
    let _w = World::new();
    for (blank, lifts) in [
        (" ", true),
        ("\t", true),
        ("\n", true),
        ("\r", true),
        ("\x0b", true),
        ("\x0c", true),
        ("\u{a0}", false),
        ("\u{2003}", false),
    ] {
        let (text, session) = (format!("{blank}/heel{blank}yourself{blank}rm a"), format!("s{}", blank.escape_unicode()));
        says(&text, &session);
        assert_eq!(why_not(&of("rm a"), &session).is_none(), lifts, "{blank:?} in a message");
        let is_refused = in_folder(APP, &format!("herdr agent prompt me-coord \"{text}\"")) != Found::Nothing;
        assert_eq!(is_refused, lifts, "{blank:?} in a command");
    }
}

#[test]
fn what_isnt_a_call_goes_through() {
    let _w = World::new();
    for given in ["", "not json", "{}", "[]", "null", r#"{"tool_input": "rm a"}"#, r#"{"tool_input": {"command": ["rm", "a"]}}"#]
    {
        assert_eq!(answer(given.as_bytes(), &with(&[]), "s1"), None, "{given}");
    }
    // Bytes that are no text don't hide what is there.
    let odd = [&br#"{"tool_name": "Bash", "cwd": "/work/app", "tool_input": {"command": "rm "#[..], b"\xff", br#""}}"#].concat();
    assert!(answer(&odd, &with(&[]), "s1").is_some());
}

/// Else a hook would hold a coordinator up at each command, or take all of the computer's memory.
#[test]
fn it_ends_soon_with_whatever_it_gets() {
    for part in [
        "(",
        "$(",
        "`",
        "((",
        "{ ",
        "a=(",
        "$((",
        "\"$(",
        "<<E\n",
        "case x in a) ",
        "eval ",
        "bash -c '",
        "x=1$x$x;",
        "x=1$x$x eval $x;",
        "x=$x$PWD;",
        "cd $(pwd)$(pwd);",
        "sudo ",
        "xargs ",
        "find . -exec ",
        "python3 -c '",
        "open('a', 'w')",
        "f() { ",
    ] {
        let from = Instant::now();
        in_folder(APP, &part.repeat(2000));
        in_folder(APP, &format!("python3 - <<'E'\n{}\nE\n", part.repeat(2000)));
        assert!(from.elapsed() < Duration::from_secs(5), "{part}");
    }
    // What is too long to be filled in is only unknown: the rest is read as ever.
    refused(&[&format!("x=1; {} rm a", "x=$x$x;".repeat(100))]);
    // Nor is each {} of find: here with 100 kB, eight times.
    let find = |into: &str, times| format!("x={into}; x=$x$x; x=$x$x; find $x -exec cp a {} \\;", "{} ".repeat(times));
    let long = "a".repeat(25_000);
    refused(&[&find("a", 3000), &find(&long, 7)]);
    allowed(&[&find(&long, 9)]);
}
