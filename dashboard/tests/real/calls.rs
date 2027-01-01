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
        ("handover", 2, "handover.sh stuck"),
        ("handover finished", 2, "handover.sh ready"),
        ("listen --now", 2, "usage: listen.sh"),
        ("listen try/x", 1, "CI says nothing on a branch called try/"),
        ("quiet --nonsense", 2, "usage: quiet.sh"),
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
    c.write("fake/herdr-down", "");
    c.exits(1, "heel quiet");
    c.has("quiet.sh: herdr workspace list: ");
    c.cd(&c.t);
    c.exits(128, "heel quiet");
    c.has("quiet.sh: git rev-parse: ");
}
