//! What the workflows say of themselves. A mistake there only shows once it's too late.

use crate::check::{files, of_the_repo, root};
use std::path::Path;

/// Each with its name and its text.
fn workflows() -> Vec<(String, String)> {
    let name = |file: &Path| file.file_stem().expect("it has a name").to_string_lossy().into_owned();
    files(".github/workflows", "yml").iter().map(|file| (name(file), of_the_repo(file))).collect()
}

fn text_of(name: &str) -> String {
    of_the_repo(format!(".github/workflows/{name}.yml"))
}

/// Those that this event starts.
fn those_with(event: &str) -> Vec<(String, String)> {
    let line = format!("\n  {event}:");
    workflows().into_iter().filter(|(_, text)| text.contains(&line)).collect()
}

fn names(all: impl IntoIterator<Item = (String, String)>) -> Vec<String> {
    all.into_iter().map(|(name, _)| name).collect()
}

const BY_EVERY_PUSH: &str = "\n  push:\n    branches: ['**']\n";

/// The jobs of one, each with its name and its lines.
fn jobs(text: &str) -> Vec<(&str, Vec<&str>)> {
    let mut jobs: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines().skip_while(|line| *line != "jobs:").skip(1) {
        match line.strip_prefix("  ").and_then(|line| line.strip_suffix(':')) {
            Some(name) if !name.starts_with([' ', '#']) => jobs.push((name, Vec::new())),
            _ => jobs.last_mut().map_or((), |(_, lines)| lines.push(line)),
        }
    }
    jobs
}

#[test]
fn every_push_runs_the_checks_and_none_runs_twice() {
    let once = "github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository";
    for name in ["checks", "install", "panes"] {
        let text = text_of(name);
        assert!(text.contains(BY_EVERY_PUSH), "{name} doesn't run at every push");
        assert!(text.contains("\n  pull_request:"), "{name} doesn't run for a fork");
        assert!(text.contains(once), "{name} runs again for the pull request");
    }
    // What has no such condition runs only for a pull request.
    assert_eq!(names(those_with("pull_request").into_iter().filter(|(_, text)| !text.contains(once))), ["perf"]);
    let perf = text_of("perf");
    assert!(!perf.contains("\n  push:"), "perf has nothing to compare with");
    assert!(perf.contains("run: tools/run.sh ran-at-push\n"), "perf doesn't look whether the push ran the checks");
}

#[test]
fn a_newer_push_ends_the_older_run_but_never_on_main_or_for_a_version() {
    let alone = "(github.ref == 'refs/heads/main' || startsWith(github.ref, 'refs/tags/')) && github.run_id || github.ref }}";
    for name in ["checks", "install", "panes"] {
        let text = text_of(name);
        let group = text.split("\nconcurrency:\n").nth(1).and_then(|rest| rest.lines().next()).unwrap_or_default();
        assert!(group.contains(alone), "{name}: two runs on main can be in one group");
    }
    assert!(!text_of("release").contains("cancel-in-progress"), "a release can be ended");
}

/// The matrix gives each machine its own part, and a failed one stops no other.
#[test]
fn ci_runs_all_parts() {
    let checks = text_of("checks");
    for text in [
        "tests/run.sh --part ${{ strategy.job-index }}/${{ strategy.job-total }}\n",
        "fail-fast: false\n",
        "tests/run.sh --lints\n",
    ] {
        assert!(checks.contains(text), "checks.yml hasn't {text}");
    }
}

/// GitHub writes a mail for each run that failed. What can't run on such a branch needs it not.
#[test]
fn a_failed_job_fails_no_run_of_a_try() {
    for (name, text) in workflows().iter().filter(|(_, text)| text.contains(BY_EVERY_PUSH)) {
        let jobs = jobs(text);
        assert!(!jobs.is_empty(), "{name} has no jobs");
        for (job, lines) in jobs {
            let is_quiet = lines.contains(&"    continue-on-error: ${{ startsWith(github.ref, 'refs/heads/try/') }}");
            let only_main =
                lines.iter().any(|line| line.starts_with("    if: ") && line.ends_with("&& github.ref == 'refs/heads/main'"));
            assert!(is_quiet || only_main, "{name}: {job} fails a run of tests/try.sh");
        }
    }
}

/// Else a job would run again, or none would.
#[test]
fn after_a_green_try_no_other_job_runs() {
    let checks = text_of("checks");
    assert!(checks.contains("if: &untried needs.tried.outputs.green != 'true'"), "checks.yml doesn't ask for the try");
    for (job, lines) in jobs(&checks).iter().filter(|(job, _)| *job != "tried") {
        let place =
            lines.iter().position(|line| *line == "    needs: tried").unwrap_or_else(|| panic!("{job} doesn't wait for the try"));
        assert!(
            lines[place + 1].starts_with("    if: ") && lines[place + 1].contains("untried"),
            "{job} runs whatever the try was"
        );
    }
    let touched = "touched: ${{ steps.paths.outputs.touched == 'true' && steps.tried.outputs.green != 'true' }}";
    for name in ["install", "panes"] {
        assert!(text_of(name).contains(touched), "{name}.yml doesn't ask for the try");
    }
    assert_eq!(
        names(workflows().into_iter().filter(|(_, text)| text.contains("run: tools/run.sh tried\n"))),
        ["checks", "install", "panes"]
    );
}

#[test]
fn only_main_and_a_version_can_write() {
    for (name, text) in those_with("push").into_iter().chain(those_with("pull_request")) {
        assert!(
            !text.lines().any(|line| line.starts_with("  ") && !line.starts_with("   ") && line.contains(": write")),
            "{name} may write"
        );
        assert!(text.contains("\npermissions:\n  contents: read\n"), "{name} has more rights than to read");
    }
    for (name, text) in workflows() {
        assert!(!text.contains("secrets.") && !text.contains("pull_request_target"), "{name} has a secret");
    }
    assert_eq!(names(workflows().into_iter().filter(|(_, text)| text.contains("contents: write"))), ["panes", "release"]);
    for (job, lines) in
        jobs(&text_of("panes")).iter().filter(|(_, lines)| lines.iter().any(|line| line.contains("contents: write")))
    {
        let only_main = "    if: github.event_name != 'pull_request' && github.ref == 'refs/heads/main'";
        assert!(lines.contains(&only_main), "panes.yml publishes elsewhere, in {job}");
    }
}

/// Each command of the tools that a workflow has is one that there is.
#[test]
fn they_call_only_what_is_there() {
    let main = of_the_repo("tools/src/main.rs");
    let mut seen = 0;
    for (name, text) in workflows() {
        for call in text.split("tools/run.sh ").skip(1) {
            let word = call.split([' ', '\n']).next().unwrap_or_default();
            if word.is_empty() || !word.bytes().all(|one| one.is_ascii_lowercase() || one == b'-') {
                continue;
            }
            assert!(main.contains(&format!("[\"{word}\"")), "{name} calls tools/run.sh {word}");
            seen += 1;
        }
        for script in text.split_whitespace().filter(|word| word.ends_with(".sh") && word.contains('/')) {
            let script = script.trim_start_matches(['(', '\'', '"']);
            let script = script.strip_prefix("/heel/").unwrap_or(script); // where a container has the checkout
            assert!(script.contains('*') || root().join(script).exists(), "{name} names {script}");
        }
    }
    assert!(seen >= 10, "only {seen}");
}
