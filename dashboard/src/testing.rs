//! Whether an agent runs tests, from the list of processes: what it runs is below it there, in the
//! background too. So it's true exactly as long as the tests run, whatever ends them.

use crate::herdr;
use crate::system::{run, run_json};
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// Programs that only run tests.
const RUNNERS: [&str; 28] = [
    "ava",
    "bats",
    "behave",
    "busted",
    "ctest",
    "cucumber",
    "cypress",
    "ginkgo",
    "gotestsum",
    "jest",
    "karma",
    "mocha",
    "nox",
    "paratest",
    "pest",
    "phpunit",
    "prove",
    "py.test",
    "pytest",
    "robot",
    "rspec",
    "shellspec",
    "testem",
    "tox",
    "trial",
    "unittest",
    "vitest",
    "wtr",
];
/// Programs that run them with `test`.
const TOOLS: [&str; 24] = [
    "artisan",
    "bazel",
    "bazelisk",
    "cabal",
    "cargo",
    "craco",
    "crystal",
    "dart",
    "deno",
    "detox",
    "dotnet",
    "flutter",
    "forge",
    "go",
    "hardhat",
    "maestro",
    "manage",
    "mix",
    "ng",
    "playwright",
    "rails",
    "react-scripts",
    "swift",
    "xcodebuild",
];
/// Programs that run what a project has named, such as `make test` or `npm run test:unit`.
const TASKS: [&str; 25] = [
    "ant", "bun", "composer", "gmake", "gradle", "gradlew", "grunt", "gulp", "hatch", "inv", "invoke", "just", "lein", "make",
    "mvn", "mvnw", "npm", "npm-cli", "nx", "pnpm", "rake", "sbt", "task", "turbo", "yarn",
];
/// What a project names something that makes sure all is well, tests included.
const CHECKS: [&str; 5] = ["check", "checks", "ci", "local-ci", "verify"];
/// Programs that run a script. The commands of a shell are processes of their own.
const SHELLS: [&str; 6] = ["bash", "dash", "fish", "ksh", "sh", "zsh"];
const LANGUAGES: [&str; 8] = ["node", "nodejs", "perl", "php", "python", "ruby", "ts-node", "tsx"];
/// Programs that run something where its processes can't be seen from here.
const ELSEWHERE: [&str; 7] = ["devcontainer", "docker", "docker-compose", "kubectl", "nerdctl", "podman", "ssh"];

/// The shell in each pane, which herdr is asked for once. After a restart of herdr it's another one.
#[derive(Default)]
pub struct Shells(HashMap<String, String>);

impl Shells {
    /// Those of these panes, each with the folder of its agent, in which tests run now, and all processes.
    pub fn look(&mut self, panes: &[(&str, &str)]) -> (HashSet<String>, HashSet<String>) {
        if panes.is_empty() {
            return Default::default();
        }
        let list = run("ps", &["x", "-ww", "-o", "pid=,ppid=,args="]).unwrap_or_default();
        let all = Processes::new(&list);
        self.0.retain(|pane, shell| all.args.contains_key(shell.as_str()) && panes.iter().any(|(its, _)| its == pane));
        for (pane, _) in panes {
            if !self.0.contains_key(*pane) {
                self.0.extend(shell(pane).map(|shell| ((*pane).to_owned(), shell)));
            }
        }
        let tests = |(pane, folder): &&(&str, &str)| self.0.get(*pane).is_some_and(|shell| all.test_below(shell, folder));
        let testing = panes.iter().filter(tests).map(|(pane, _)| (*pane).to_owned()).collect();
        (testing, all.args.keys().map(|pid| (*pid).to_owned()).collect())
    }
}

fn shell(pane: &str) -> Option<String> {
    let pid = |answer: serde_json::Value| Some(answer.pointer("/result/process_info/shell_pid")?.as_i64()?.to_string());
    let asked = herdr::ask("pane.process_info", json!({"pane_id": pane})).ok().and_then(pid);
    asked.or_else(|| pid(run_json("herdr", &["pane", "process-info", "--pane", pane])?))
}

/// A list of processes, each line with a process, its parent and its command.
struct Processes<'a> {
    args: HashMap<&'a str, Vec<&'a str>>,
    below: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Processes<'a> {
    fn new(list: &'a str) -> Self {
        let (mut args, mut below) = (HashMap::new(), HashMap::<_, Vec<_>>::new());
        for line in list.lines() {
            let mut words = line.split_whitespace();
            if let (Some(pid), Some(parent)) = (words.next(), words.next()) {
                args.insert(pid, words.collect());
                below.entry(parent).or_default().push(pid);
            }
        }
        Processes { args, below }
    }

    fn test_below(&self, shell: &str, folder: &str) -> bool {
        let (mut next, mut seen) = (vec![shell], HashSet::new());
        while let Some(pid) = next.pop() {
            if !seen.insert(pid) {
                continue; // no list should have a circle
            }
            if self.args.get(pid).is_some_and(|args| tests(args, folder, false)) {
                return true;
            }
            next.extend(self.below.get(pid).into_iter().flatten());
        }
        false
    }
}

/// Whether this command runs tests. In doubt it doesn't: then the row says "working", which is true as well.
fn tests(words: &[&str], folder: &str, script: bool) -> bool {
    let Some((&program, args)) = words.split_first() else { return false };
    // Only folders inside the project say something: it may itself be in one named test.
    let inside = program.strip_prefix(folder).filter(|_| !folder.is_empty()).and_then(|path| path.strip_prefix('/'));
    let file = program.rsplit('/').next().unwrap_or_default();
    let path = inside.unwrap_or(if program.starts_with('/') { file } else { program });
    let lower = file.trim_start_matches('-').to_lowercase();
    let stem = lower.split('.').next().unwrap_or_default();
    let name = stem.trim_end_matches(|c: char| c.is_ascii_digit()); // python3.12
    let is = |some: &[&str]| some.contains(&name);
    // What it's told to do, without flags, and without what comes after `--`.
    let told = || args.iter().take_while(|word| **word != "--").filter(|word| !word.starts_with('-'));

    if is(&SHELLS) || is(&LANGUAGES) {
        return script_of(args, is(&SHELLS)).is_some_and(|script| tests(script, folder, true)) || args.contains(&"--test");
    }
    if name == "java" {
        // gradlew and mvn turn into this.
        let main = args.iter().rposition(|word| word.to_lowercase().contains("gradle") || word.contains("classworlds"));
        return main.is_some_and(|main| tests(&[&["gradle"], &args[main + 1..]].concat(), folder, false));
    }
    if is(&ELSEWHERE) {
        return tests_elsewhere(name, args, folder);
    }
    // One that waits for changes never ends: it says nothing about what goes on.
    let watch = |word: &&str| word.split(':').any(|part| part == "watch");
    if args.iter().any(|word| word.starts_with("--watch") && !word.ends_with("=false")) || !script && told().any(watch) {
        return false;
    }
    RUNNERS.contains(&lower.as_str())
        || is(&RUNNERS)
        || is(&TOOLS)
            && told()
                .take_while(|word| !["run", "add", "install"].contains(word))
                .any(|word| ["test", "tests", "nextest"].contains(word))
        || is(&TASKS)
            && !told().next().is_some_and(|first| ["add", "ci", "i", "install", "remove", "require", "update"].contains(first))
            && told().any(|word| CHECKS.contains(word) || says_test(word))
        || named_test(path, script)
        || script && CHECKS.contains(&stem)
}

/// The same for what runs in a container or on another computer: only the command there says it, not the name of the
/// host or the container. An image without a command is one for tests if it's named so.
fn tests_elsewhere(name: &str, args: &[&str], folder: &str) -> bool {
    let ssh = name == "ssh";
    let from = if ssh { Some(0) } else { args.iter().position(|word| ["run", "exec"].contains(word)).map(|at| at + 1) };
    let Some(mut rest) = from.map(|from| &args[from..]) else { return false };
    // Most flags of docker take a value, and some of ssh.
    let alone = |flag: &str| match ssh {
        true => flag.len() != 2 || !flag.ends_with(|c| "BbcDEeFIiJLlmOopQRSWw".contains(c)),
        false => {
            flag.contains('=')
                || ["--rm", "--init", "--build", "--no-deps", "--quiet", "--tty", "--interactive"].contains(&flag)
                || !flag.starts_with("--") && flag[1..].chars().all(|c| "ditTq".contains(c))
        }
    };
    let command = rest.iter().position(|word| *word == "--").filter(|_| name == "kubectl");
    if let Some(at) = command {
        rest = &rest[at + 1..];
    } else {
        while let Some(flag) = rest.first().filter(|word| word.starts_with('-')) {
            rest = rest.get(if alone(flag) { 1 } else { 2 }..).unwrap_or_default();
        }
        if name != "devcontainer" {
            let Some((target, command)) = rest.split_first() else { return false };
            if command.is_empty() {
                return !ssh && says_test(target);
            }
            rest = command;
        }
    }
    // The commands of a shell there are no processes here.
    if let [shell, flag, commands @ ..] = rest {
        if SHELLS.contains(&shell.rsplit('/').next().unwrap_or_default()) && flag.starts_with('-') && flag.ends_with('c') {
            rest = commands;
        }
    }
    rest.split(|word| ["&&", "||", "|", ";"].contains(word)).any(|one| {
        let before = |word: &&&str| word.contains('=') || ["env", "exec", "sudo", "time"].contains(*word);
        tests(&one.iter().skip_while(before).copied().collect::<Vec<_>>(), folder, false)
    })
}

/// The script that a shell or a language runs, with its own words. None if it's given the code itself.
fn script_of<'a, 'b>(args: &'b [&'a str], shell: bool) -> Option<&'b [&'a str]> {
    let mut at = 0;
    while let Some(word) = args.get(at) {
        match *word {
            "-" => return None,
            "-m" if !shell => return args.get(at + 1..),
            "-c" | "-e" if !shell => return None,
            "-r" | "--require" | "--import" | "--loader" | "-W" | "-X" | "-o" => at += 1,
            flag if shell && flag.starts_with('-') && !flag.starts_with("--") && flag.contains('c') => return None,
            flag if flag.starts_with('-') => {}
            _ => return Some(&args[at..]),
        }
        at += 1;
    }
    None
}

/// Whether a file is named as tests are, or is in a folder for them. Others' packages say nothing of what runs.
fn named_test(path: &str, script: bool) -> bool {
    let (folders, file) = path.rsplit_once('/').unwrap_or(("", path));
    let folder = |name: &str| ["test", "tests", "spec", "specs", "__tests__", "e2e"].contains(&name);
    let theirs = |name: &str| ["node_modules", "site-packages", "vendor"].contains(&name);
    !folders.split('/').any(theirs) && folders.split('/').any(folder)
        || says_test(file) && (script || file != "test") // that one compares
        || script && file.split(['.', '_', '-']).any(|word| word == "spec")
}

/// Whether one of the words in it is test: test:unit, run_tests.sh, testDebugUnitTest, but not latest.
fn says_test(name: &str) -> bool {
    let (mut words, mut small) = (String::new(), false);
    for c in name.chars() {
        if small && c.is_uppercase() {
            words.push(' ');
        }
        small = c.is_lowercase();
        words.extend(c.to_lowercase());
    }
    let mut words = words.split(|c: char| !c.is_alphanumeric());
    words.any(|word| ["test", "tests", "e2e"].contains(&word) || word.starts_with("runtest"))
}

#[cfg(test)]
mod checks {
    use super::*;

    const FOLDER: &str = "/home/me/test/app";

    fn is_test(command: &str) -> bool {
        tests(&command.split_whitespace().collect::<Vec<_>>(), FOLDER, false)
    }

    #[test]
    fn commands_that_run_tests_are_known() {
        for command in [
            "cargo test --quiet --locked",
            "/home/me/.cargo/bin/cargo +nightly nextest run",
            "go test ./...",
            "go -C server test ./...",
            "npm test",
            "vitest --watch=false",
            "bash tests/run.sh watch-ci",
            "bash tests/run.sh watch",
            "npm run test:unit",
            "node /usr/lib/node_modules/npm/bin/npm-cli.js run check",
            "pnpm --filter web test",
            "yarn e2e",
            "bun test",
            "node --test",
            "node /home/me/test/app/node_modules/.bin/jest --watch=false",
            "node node_modules/vitest/vitest.mjs run",
            "node /home/me/test/app/node_modules/.bin/playwright test",
            "node --require ts-node/register node_modules/.bin/mocha",
            "/usr/bin/python3.12 -m pytest -x",
            "/opt/Python.app/Contents/MacOS/Python -m unittest",
            "python3 /home/me/test/app/.venv/bin/pytest",
            "python manage.py test shop",
            "python3 -I tests/perf.py",
            "ruby /usr/bin/rspec",
            "ruby bin/rails test",
            "php artisan test",
            "bash tests/run.sh report",
            "/bin/bash /home/me/test/app/tests/run.sh",
            "bash -x ./run_tests.sh",
            "sh scripts/check.sh",
            "bash test-report.sh",
            "./tests/run",
            "make test",
            "make -j8 check",
            "just verify",
            "bash /usr/local/bin/flutter test",
            "swift-test --parallel",
            "xcodebuild -scheme App -destination name=iPhone build test",
            "java -Xmx64m -Dorg.gradle.appname=gradlew -classpath /x/gradle-wrapper.jar org.gradle.wrapper.GradleWrapperMain testDebugUnitTest",
            "java -classpath /x/plexus-classworlds.jar org.codehaus.plexus.classworlds.launcher.Launcher verify",
            "docker run --rm -v /home/me/test/app:/repo app tests/run.sh",
            "docker run --rm app-tests",
            "docker compose exec -T web npm test",
            "docker exec -it web sh -c cd app && npm test",
            "docker run --rm --name tests -e CI=1 app go test ./...",
            "podman run -it --rm app-e2e",
            "kubectl exec web -n shop -- pytest -x",
            "devcontainer exec --workspace-folder . npm test",
            "ssh server cd app && npm test",
            "ssh -tt -p 2222 me@server CI=1 make check",
        ] {
            assert!(is_test(command), "{command}");
        }
    }

    #[test]
    fn other_commands_are_not() {
        for command in [
            "",
            "-zsh",
            "claude --permission-mode auto",
            "/bin/zsh -c source ~/snapshot.sh && eval 'npm test'",
            "bash -lc npm test",
            "git commit -m run npm test",
            "git push -u origin test/local-ci",
            "grep -rn cargo test tests/run.sh",
            "vim tests/run.sh",
            "cat /home/me/test/app/tests/run.sh",
            "/bin/test -x tests/run.sh",
            "cargo build --tests",
            "cargo run -- test",
            "cargo add test",
            "go build ./test",
            "npm install test-utils",
            "npm ci",
            "npm run dev",
            "node /home/me/test/app/server.js",
            "node server.js --env test",
            "node node_modules/@playwright/test/cli.js install",
            "node scripts/latest-version.js",
            "python3 -c import test",
            "python3 -I - tests/run.sh",
            "python3 -m http.server",
            "/home/me/test/app/bin/serve",
            "/home/me/tests/tool",
            "bash /home/me/.claude/skills/heel-watch/watch-ci.sh feat/test",
            "make build",
            "java -jar app.jar test",
            "docker build -t app-tests -f tests/Dockerfile .",
            "docker run --name tests -v ./tests:/x postgres",
            "docker logs app-tests",
            "node /w/app/node_modules/.bin/jest --watch",
            "npx jest --watchAll",
            "npm run test:watch",
            "npm test -- --watch",
            "vitest watch",
            "cargo watch -x test",
            "docker compose up test-db",
            "docker exec app-test sleep 600",
            "docker compose exec web tail -f tests/x.log",
            "docker run --rm test-db postgres -c x=1",
            "kubectl exec test-web -- tail -f log",
            "docker exec",
            "ssh test-server",
            "ssh test-server tail -f log",
            "ssh -i ~/.ssh/test server uptime",
            "[cargo] <defunct>",
        ] {
            assert!(!is_test(command), "{command}");
        }
    }

    #[test]
    fn only_what_is_below_the_shell_counts() {
        let list = "
            100     1 -zsh
            110   100 claude
            120   110 /bin/zsh -c eval 'npm test'
            130   120 npm test
            200     1 -zsh
            210   200 claude
            220   210 sleep 5
            300     1 npm test
            400   401 -zsh
            401   400 sh
        ";
        let all = Processes::new(list);
        assert!(all.test_below("100", FOLDER) && all.test_below("120", FOLDER));
        for shell in ["200", "400", "999"] {
            assert!(!all.test_below(shell, FOLDER), "{shell}");
        }
    }
}
