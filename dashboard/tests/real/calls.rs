//! What a command says to a call that is wrong, or that nothing can come of, and the status that it ends with. Whoever calls it goes by both.

use crate::check::Check;

#[test]
fn a_wrong_call_prints_the_usage_or_what_is_wrong() {
    let c = Check::new();
    c.passes("git branch feat/x");
    for (command, status, says) in [
        ("answer", 2, "usage: answer.sh <agent>"),
        ("answer feat-x", 2, "usage: answer.sh <agent>"),
        ("answer feat-x ''", 2, "usage: answer.sh <agent>"),
        ("answer feat-x blue", 1, "no live agent named feat-x"),
        ("cleanup", 1, "Nothing was removed: this session isn't in herdr."),
        ("cleanup --nonsense", 2, "usage: cleanup.sh"),
        ("cleanup feat-x feat-y", 1, "Nothing was removed: name one topic at a time"),
        ("handover", 2, "handover.sh stuck"),
        ("handover finished", 2, "handover.sh ready"),
        ("listen --now", 2, "usage: listen.sh"),
        ("listen try/x", 1, "CI says nothing on a branch called try/"),
        ("order", 2, "usage: order.sh <workspace id>"),
        ("order a b", 2, "usage: order.sh <workspace id>"),
        ("quiet --nonsense", 2, "usage: quiet.sh"),
        ("start-lead", 2, "start-lead.sh <type>/<slug>"),
        ("start-lead Fix/x", 1, "start-lead: "),
        ("start-worker", 2, "usage: start-worker.sh <tab name>"),
        ("start-worker tests --nonsense", 2, "usage: start-worker.sh <tab name>"),
        ("start-worker 'my tests'", 1, "start-worker: a tab name is one short word"),
        ("start-worker docs", 1, "start-worker: only the lead of a topic"),
        ("sweep --nonsense", 2, "usage: sweep.sh"),
        ("sweep --check nobody", 1, "nobody"),
        ("sweep-loop.sh", 1, "CLAUDE_PID names no live process"),
        ("sweep-loop.sh --nonsense", 2, "usage: sweep-loop.sh"),
        ("tell-agent", 2, "usage: tell-agent.sh <agent>"),
        ("tell-agent feat-x", 2, "usage: tell-agent.sh <agent>"),
        ("tell-agent feat-x ' '", 2, "usage: tell-agent.sh <agent>"),
        ("tell-agent feat-x a b", 2, "usage: tell-agent.sh <agent>"),
        ("tell-agent feat-x -", 2, "usage: tell-agent.sh <agent>"), // and there is nothing to read
        ("tell-agent feat-x 'do it'", 1, "no live agent named feat-x"),
        ("topic", 2, "topic.sh <branch> hold"),
        ("topic --help", 2, "topic.sh <branch> hold"),
        ("topic feat/x approve", 2, "topic.sh <branch> hold"),
        ("topic feat/x release now", 2, "topic.sh <branch> hold"),
        ("topic feat/typo hold", 1, "topic.sh: there is no branch feat/typo"),
        ("topic feat/x go now", 2, "topic.sh <branch> hold"),
        ("topic feat/x waits", 2, "topic.sh <branch> hold"),
        ("topic feat/x waits feat/x", 2, "topic.sh <branch> hold"),
        ("wait-agent", 2, "usage: wait-agent.sh"),
        ("wait-agent --next", 2, "usage: wait-agent.sh"),
        ("wait-agent feat-x --nonsense", 2, "usage: wait-agent.sh"),
        ("wait-agent feat-x --later", 2, "usage: wait-agent.sh"),
        ("wait-agent feat-x --commit --now", 2, "usage: wait-agent.sh"),
        ("wait-agent feat-x", 1, "no live agent named feat-x"),
        ("waiting --nonsense", 2, "waiting.sh --all"),
        ("watch-ci", 2, "usage: watch-ci.sh"),
    ] {
        c.exits(status, format!("heel {command}").as_str());
        c.has(says);
    }
    c.exits(1, ["TURN_FILE=/nowhere/a.json", "heel", "listen"]);
    c.has("it's for a coordinator");
    c.exits(1, ["HERDR_ENV=", "heel", "start-worker", "docs"]);
    c.has("from inside a herdr pane");
    c.write("fake/herdr-down", "");
    c.exits(1, "heel quiet");
    c.has("quiet.sh: herdr workspace list: ");
    c.cd(&c.t);
    c.exits(128, "heel quiet");
    c.has("quiet.sh: git rev-parse: ");
}

/// What Claude answers to a word that it doesn't know, what the program says, and what the / menu shows. And where a word only counts in
/// Claude, `heel` says so, and starts nothing.
#[test]
fn every_list_of_words_has_it() {
    let c = Check::new();
    c.write("home/.config/heel/coordinator.md", "role\n");
    let skill = c.text("heel/skills/heel/SKILL.md");
    let paragraph = |begin: &str| skill.split("\n\n").find_map(|part| part.split_once(begin)).expect("it's there").1;
    let unknown = paragraph("- **Anything else:**");
    let hint = skill.lines().find(|line| line.starts_with("argument-hint:")).expect("it's there");
    c.exits(1, "skills/heel/start.sh nonsense");
    for word in ["report", "usage", "settings", "kickoff", "cleanup", "yourself"] {
        assert!(unknown.contains(&format!("/heel {word}")), "an unknown word doesn't list /heel {word}: {unknown}");
        assert!(hint.contains(word), "{hint}");
        c.has(&format!("/heel {word}"));
    }
    for word in ["kickoff", "cleanup", "yourself"] {
        c.exits(1, ["bin/heel", word]);
        c.has(&format!("type /heel {word}"));
    }
    c.not_called(" create ");
}
