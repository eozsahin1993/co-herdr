//! What topic.sh keeps, in the real git's settings. When it does is in dashboard/src/topic/tests/.

use crate::check::Check;

#[test]
fn each_word_is_kept_as_it_was_said() {
    let c = Check::new();
    c.passes("git branch feat/x");
    let long = "é".repeat(400);
    let cut = "é".repeat(300) + "...";
    for locale in ["C", "en_US.UTF-8"] {
        c.set("LC_ALL", locale);
        for (said, kept) in [
            ("👍", "👍"),
            ("да, сливай", "да, сливай"),
            ("好", "好"),
            ("yes\nmerge \"it\" $HOME \\ # now;", "yes merge \"it\" $HOME \\ # now;"),
            (long.as_str(), cut.as_str()),
        ] {
            c.passes(["heel", "topic", "feat/x", "merge", said]);
            assert_eq!(c.asks("git config --get branch.feat/x.coordMergeWords"), kept, "{locale}");
            assert_eq!(c.asks("heel topic feat/x"), format!("the user says it can be merged: {kept}"), "{locale}");
        }
        c.exits(1, "heel topic feat/x merge ...");
    }
}

/// From its own worktree too. A commit that its lead hasn't pushed yet can't be what they meant.
#[test]
fn their_word_is_about_what_was_pushed() {
    let c = Check::new();
    c.cd(c.worktree("feat/x"));
    c.passes("git commit -q --allow-empty -m work");
    c.passes("heel topic feat/x merge 'merge it'");
    assert_eq!(c.asks("git config --get branch.feat/x.coordMergeAt"), c.commit("HEAD"));
    c.passes("git push -q origin feat/x");
    c.passes("git commit -q --allow-empty -m more");
    c.passes("heel topic feat/x merge 'merge it'");
    assert_eq!(c.asks("git config --get branch.feat/x.coordMergeAt"), c.commit("HEAD~1"));
}

#[test]
fn it_goes_with_the_branch() {
    let c = Check::new();
    c.passes("git branch feat/x");
    c.passes("heel topic feat/x hold 'for now'");
    c.passes("heel topic feat/x review mine");
    c.passes("git config --get-regexp coord");
    c.passes("git branch -q -D feat/x");
    c.exits(1, "git config --get-regexp coord");
    // git takes any name without a word, and then nothing is held.
    c.exits(1, "heel topic feat/x hold");
    c.exits(1, "git config --get-regexp coord");
}
