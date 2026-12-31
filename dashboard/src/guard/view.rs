//! What a coordinator reads when something is refused.

pub fn change(what: &str) -> String {
    format!(
        "A coordinator and its subagents make no changes ({what}): give it to a lead, with the heel-kickoff skill. Scratch files \
         go in /tmp."
    )
}

pub fn merge() -> String {
    "Merge only on a yes of the heel-watch skill's may-merge.sh <branch> <the commit you checked>, right before, and with the \
     option it gives: --match-head-commit <commit>. Run it in a command of its own. One from a fork is the user's to merge, on \
     GitHub."
        .to_owned()
}
