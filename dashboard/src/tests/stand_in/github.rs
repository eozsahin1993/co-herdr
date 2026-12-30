//! A made-up GitHub, and what gh does with it. For the tests in Rust and in shell, which both only write down what it has, see
//! files.rs:
//!
//! - `pulls`: the pull requests, as gh gives them, one after the other. `branch` and `base` can stand for `headRefName` and `baseRefName`
//! - `runs`: the workflow runs, the newest first. Only one with a `headSha` or a `headBranch` is told from those of others
//! - `jobs-<run>`: the jobs of that run
//! - `releases`: with `tagName`, `isDraft` and `isPrerelease`. `programs` is a folder with the files of one
//!
//! `gh-down`: it can't ask GitHub. `not-github`: no remote is a GitHub that it knows. `no-checks` and `no-runs`: its token can't read those.

use super::files::Files;
use super::said::Said;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};

const NOT_ALLOWED: &str = "Resource not accessible by personal access token";

/// What gh does with those words, None if it doesn't know them here. Each call is in `calls`.
pub fn run(files: &mut Files, args: &[&str]) -> Option<Said> {
    files.add_line("calls", &format!("gh {}", args.join(" ")));
    let word = |at: usize| args.get(at).copied().unwrap_or_default();
    if files.has("gh-down") {
        return Some(Said::fails(4, "gh: not logged in"));
    }
    if files.has("not-github") && word(0) != "auth" {
        return Some(Said::fails(
            1,
            "none of the git remotes configured for this repository point to a known GitHub host. To tell gh about a new GitHub \
             host, please use `gh auth login`",
        ));
    }
    let asks_checks = files.has("no-checks") && args.iter().any(|arg| arg.contains("statusCheckRollup"));
    let id = word(2);
    Some(match (word(0), word(1)) {
        ("pr", "list" | "view") if asks_checks => Said::fails(1, NOT_ALLOWED),
        ("run", "list") if files.has("no-runs") => Said::fails(1, NOT_ALLOWED),
        ("pr", "list") => {
            // Only those that are open, unless it's told otherwise.
            let state = option(args, "--state").or(Some("open"));
            let (branch, base) = (option(args, "--head"), option(args, "--base"));
            let is = |pull: &Value, name: &str, wanted: Option<&str>| wanted.is_none_or(|wanted| pull[name] == wanted);
            let its = pulls(files).into_iter().filter(|pull| {
                is(pull, "state", state.filter(|state| *state != "all"))
                    && is(pull, "headRefName", branch)
                    && is(pull, "baseRefName", base)
            });
            answer(args, its.take(limit(args, 30)).collect())
        }
        // One that is open goes before the others of that branch.
        ("pr", "view") => {
            let of = |pull: &Value| {
                pull["headRefName"] == id || pull["number"].as_u64().is_some_and(|number| number.to_string() == id)
            };
            let (open, others): (Vec<Value>, _) = pulls(files).into_iter().filter(of).partition(|pull| pull["state"] == "open");
            match open.into_iter().chain(others).next() {
                Some(mut pull) => {
                    pull["state"] = json!(pull["state"].as_str().unwrap_or_default().to_uppercase());
                    answer(args, pull)
                }
                None if id.bytes().all(|c| c.is_ascii_digit()) => Said::fails(
                    1,
                    &format!("GraphQL: Could not resolve to a PullRequest with the number of {id}. (repository.pullRequest)"),
                ),
                None => Said::fails(1, &format!("no pull requests found for branch \"{id}\"")),
            }
        }
        ("run", "list") => {
            let is = |run: &Value, name: &str, wanted: Option<&str>| {
                wanted.is_none_or(|wanted| run[name] == wanted || run[name].is_null() && name != "event")
            };
            let its = all(files, "runs").into_iter().filter(|run| {
                is(run, "headSha", option(args, "--commit"))
                    && is(run, "headBranch", option(args, "--branch"))
                    && is(run, "event", option(args, "--event"))
            });
            answer(args, its.take(limit(args, 20)).collect())
        }
        ("run", "view") if !files.has(&format!("jobs-{id}")) => Said::fails(1, &format!("run {id} couldn't be found")),
        ("run", "view") => answer(args, json!({"jobs": all(files, &format!("jobs-{id}"))})),
        // `default-branch`: its name, if it isn't main. Empty: it says none. example/earlier is the name that it had before.
        // example/gone isn't there, and for example/down GitHub gives no answer.
        ("repo", "view") => {
            let repo = match id {
                "example/gone" => {
                    let words = "GraphQL: Could not resolve to a Repository with the name 'example/gone'. (repository)";
                    return Some(Said::fails(1, words));
                }
                "example/down" => return Some(Said::fails(1, "HTTP 502: Bad Gateway (https://api.github.com/graphql)")),
                "example/earlier" => "example/app",
                repo if repo.contains('/') => repo,
                _ => "example/app",
            };
            let name = files.text("default-branch").unwrap_or("main".to_owned());
            let branch = if name.trim().is_empty() { Value::Null } else { json!({"name": name.trim_end()}) };
            answer(args, json!({"nameWithOwner": repo, "defaultBranchRef": branch}))
        }
        ("release", "list") => {
            let is_out = |one: &Value| one["isDraft"] != true && one["isPrerelease"] != true;
            answer(args, files.list("releases").into_iter().filter(is_out).collect())
        }
        ("release", "view" | "download") if !files.list("releases").iter().any(|one| one["tagName"] == id) => {
            Said::fails(1, "release not found")
        }
        ("release", "view") => Said::nothing(),
        ("release", "download") if word(3) == "--dir" => download(files, word(4), args),
        ("release", "create") => {
            files.put("created", &args.iter().map(|arg| format!("{arg}\n")).collect::<String>());
            Said::nothing()
        }
        ("api", path) if path.starts_with("repos/") && path.contains("/commits/") => {
            files.text("remote-commit").map_or_else(|| Said::fails(1, "gh: Not Found (HTTP 404)"), |commit| Said::text(&commit))
        }
        ("api", "-X") | ("extension", "list") | ("auth", "status") => Said::nothing(),
        // `gh-logged-out`: nobody is yet. `gh-declined`: nor does the user want to.
        ("auth", "token") if files.has("gh-logged-out") => Said::fails(1, "no oauth token found"),
        ("auth", "token") => Said::text("token\n"),
        ("auth", "login") if args.contains(&"--help") => Said::text("      --skip-ssh-key\n"),
        ("auth", "login") if files.has("gh-declined") => Said::fails(1, ""),
        ("auth", "login") => {
            files.remove("gh-logged-out");
            Said::nothing()
        }
        _ => return None,
    })
}

/// The files in `programs` whose names are like a --pattern, which can end with *. Without one, all of them.
fn download(files: &Files, to: &str, args: &[&str]) -> Said {
    let patterns: Vec<&str> = args.windows(2).filter(|words| words[0] == "--pattern").map(|words| words[1]).collect();
    let is_like = |name: &str, pattern: &str| pattern.strip_suffix('*').map_or(name == pattern, |begin| name.starts_with(begin));
    let is_wanted = |name: &str| patterns.is_empty() || patterns.iter().any(|pattern| is_like(name, pattern));
    let all = fs::read_dir(files.folder().join("programs")).into_iter().flatten().flatten();
    let all: Vec<_> = all.map(|file| (file.path(), file.file_name().to_string_lossy().into_owned())).collect();
    let wanted: Vec<_> = all.iter().filter(|(_, name)| is_wanted(name)).collect();
    if wanted.is_empty() {
        return Said::fails(1, if all.is_empty() { "no assets to download" } else { "no assets match the file pattern" });
    }
    if wanted.iter().any(|(file, name)| fs::copy(file, format!("{to}/{name}")).is_err()) {
        return Said::fails(1, "it can't be written there");
    }
    Said::nothing()
}

/// Only the fields that are asked for, as gh does, and with --jq what that makes of them.
fn answer(args: &[&str], found: Value) -> Said {
    let found = match (option(args, "--json"), found) {
        (None, found) => found,
        (Some(fields), Value::Array(all)) => all.into_iter().map(|one| only(fields, one)).collect(),
        (Some(fields), one) => only(fields, one),
    };
    let Some(query) = option(args, "--jq") else { return Said::json(&found) };
    let jq = Command::new("jq").args(["-r", query]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut jq = jq.expect("there is no jq");
    let mut stdin = jq.stdin.take().expect("it was asked for");
    let _ = stdin.write_all(found.to_string().as_bytes());
    drop(stdin);
    let done = jq.wait_with_output().expect("jq gave no answer");
    let text = |out: &[u8]| String::from_utf8_lossy(out).into_owned();
    Said { out: text(&done.stdout), words: text(&done.stderr), status: done.status.code().unwrap_or(1) }
}

fn only(fields: &str, one: Value) -> Value {
    fields.split(',').filter_map(|field| Some((field.to_owned(), one.get(field)?.clone()))).collect::<Map<_, _>>().into()
}

fn pulls(files: &Files) -> Vec<Value> {
    let mut pulls = all(files, "pulls");
    for pull in &mut pulls {
        for (name, short) in [("headRefName", "branch"), ("baseRefName", "base")] {
            if pull[name].is_null() {
                pull[name] = pull[short].clone();
            }
        }
    }
    pulls
}

/// Whatever is written there, one after the other or in a list.
fn all(files: &Files, name: &str) -> Vec<Value> {
    let flat = |one| if let Value::Array(all) = one { all } else { vec![one] };
    files.list(name).into_iter().flat_map(flat).collect()
}

/// The value after that word, None without it.
fn option<'a>(args: &[&'a str], name: &str) -> Option<&'a str> {
    args.windows(2).find(|words| words[0] == name).map(|words| words[1])
}

fn limit(args: &[&str], or: usize) -> usize {
    option(args, "--limit").and_then(|limit| limit.parse().ok()).unwrap_or(or)
}
