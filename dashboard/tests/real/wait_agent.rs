//! wait-agent.sh --commit, with the real git. The rest of it is in dashboard/src/wait_agent/tests/.

use crate::check::Check;

/// What it says of one that runs that in its turn. The wait looks at the commit first and then asks herdr for the end of the turn: there it's
/// done.
#[track_caller]
fn with_commit(work: &str) -> String {
    let c = Check::new();
    let tree = c.worktree("feat/x");
    c.agent("feat-x", "idle", &tree);
    c.cd(&tree);
    let herdr = c.made_up("herdr");
    c.script("herdr", &format!("#!/usr/bin/env bash\n[[ $* != *--timeout* ]] || {{ {work}; }}\nexec '{herdr}' \"$@\"\n"));
    c.asks("heel wait-agent feat-x --commit")
}

/// A turn can also have ended with a question: that must not go unheard. Nor that it left something behind.
#[test]
fn commit_says_what_is_new_or_that_nothing_is() {
    let said = with_commit("git commit -q --allow-empty -m 'the fix'");
    assert!(said.starts_with("feat-x done") && said.contains("the fix"), "{said}");
    for work in [":", "git commit -q --allow-empty -m half; echo x >more"] {
        assert_eq!(with_commit(work), "feat-x settled, without a new commit and a clean tree", "{work}");
    }
}
