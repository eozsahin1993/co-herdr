//! What an agent was told with tell-agent.sh: whether it has read it, and what the hook gives it.

use super::*;
use crate::shared::turn::Order;

/// The coordinator told it that: typed, or kept for its hook.
fn told(its: &Its, texts: &[(&str, bool)]) {
    let at = its.w.state().now;
    its.change(|record| {
        for (text, kept) in texts {
            let n = record.orders.len() as i64 + 1;
            let new = Order { n: Some(n), at: Some(at), text: Some((*text).to_owned()), kept: *kept, ..Order::default() };
            record.orders.push(new);
        }
    });
}

/// Those that it hasn't read: the number, and whether the hook is to give it that.
fn unread(its: &Its) -> Vec<(i64, bool)> {
    its.record().unread().map(|order| (order.n.unwrap(), order.kept)).collect()
}

/// That event gives it these.
#[track_caller]
fn is_given(its: &Its, name: &str, more: Value, texts: &[&str]) {
    let Then::Say(answer) = its.event(name, more) else { panic!("{name} gave it nothing") };
    let note = format!("{KEPT}\n\n{}", texts.join("\n\n"));
    assert_eq!(answer, json!({"hookSpecificOutput": {"hookEventName": name, "additionalContext": note}}));
    assert_eq!(unread(its), []);
}

const MORE: &str = "From the coordinator: and\tthat\n\nwith 👍";

#[test]
fn what_comes_as_it_was_typed_is_read() {
    for prompt in [
        "From the coordinator: and that with 👍",
        "<pasted_content id=\"a1\">\nFrom the coordinator: and\n    that\n\nwith 👍\n</pasted_content id=\"a1\">",
    ] {
        let its = lead();
        told(&its, &[(MORE, false)]);
        let at = its.w.state().now;
        its.prompt(prompt);
        assert_eq!((unread(&its), its.talks()), (vec![], false), "{prompt}");
        its.is_by(By::Coordinator, true);
        assert_eq!(its.record().ordered, Some(at));
        its.is_sent_back(json!({}));
    }
    // Only a part of it came.
    let its = lead();
    told(&its, &[(MORE, false)]);
    its.prompt("From the coordinator: and that");
    assert_eq!(unread(&its), [(1, false)]);
    its.is_by(By::Coordinator, true);
}

/// Claude Code can make one prompt of two.
#[test]
fn two_can_come_at_once() {
    let pasted = format!("<pasted_content id=\"a\">{MORE}</pasted_content id=\"a\">\n{ORDER}\n{ORDER}");
    let both = format!(
        "<pasted_content id=\"a\">{ORDER}</pasted_content id=\"a\">\n<pasted_content id=\"b\">{MORE}</pasted_content id=\"b\">"
    );
    for prompt in [format!("{ORDER}\n{MORE}"), both, pasted] {
        let its = lead();
        told(&its, &[(ORDER, false), (MORE, false)]);
        its.prompt(&prompt);
        assert_eq!((unread(&its), its.talks()), (vec![], false), "{prompt}");
        its.is_by(By::Coordinator, true);
    }
}

/// The first one was lost, or it's still to come.
#[test]
fn one_can_begin_with_another() {
    let longer = format!("{ORDER} on the branch");
    let its = lead();
    told(&its, &[(ORDER, false), (&longer, false)]);
    is_given(&its, "UserPromptSubmit", json!({"prompt": longer}), &[ORDER]);
    assert!(!its.talks());
    its.is_by(By::Coordinator, true);
    let its = lead();
    told(&its, &[(&longer, false), (ORDER, false)]);
    its.prompt(&longer);
    assert_eq!((unread(&its), its.talks()), (vec![(2, false)], false));
}

/// The user wrote in between. So it's about the later one, whichever comes first.
#[test]
fn an_earlier_one_never_takes_back_what_a_later_one_says() {
    let its = lead();
    told(&its, &[(MORE, false)]);
    its.w.passes(1);
    its.prompt("what does this do?");
    its.stops(json!({}));
    its.w.passes(1);
    told(&its, &[(ORDER, false)]);
    let at = its.w.state().now;
    is_given(&its, "UserPromptSubmit", json!({"prompt": ORDER}), &[MORE]);
    assert_eq!((its.record().ordered, its.talks()), (Some(at), false));
    its.is_by(By::Coordinator, true);
    its.is_sent_back(json!({}));
    // Nor is it from a time to come, if the clock was set back: what the user writes now is later.
    let its = lead();
    its.prompt(ORDER);
    let now = its.w.state().now;
    its.change(|record| record.ordered = Some(now + 600.0));
    told(&its, &[(MORE, true)]);
    is_given(&its, "Stop", json!({}), &[MORE]);
    assert_eq!(its.record().ordered, Some(its.w.state().now));
}

/// What the user had begun to type there is sent with it.
#[test]
fn what_else_is_in_it_is_the_users() {
    for prompt in [format!("wait, {ORDER}"), format!("{ORDER}\nno, wait")] {
        let its = lead();
        told(&its, &[(ORDER, false)]);
        its.prompt(&prompt);
        assert_eq!((unread(&its), its.talks()), (vec![], true), "{prompt}");
        its.is_by(By::User, false);
        its.stops(json!({}));
    }
}

/// Its turn would be over, the user has answered, or something else comes: with the first of these it gets what is kept.
#[test]
fn what_is_kept_comes_as_soon_as_it_can() {
    let its = lead();
    its.prompt("what does this do?");
    let wrote = its.w.state().now;
    told(&its, &[(ORDER, true), (MORE, true)]);
    is_given(&its, "Stop", json!({"last_assistant_message": "This."}), &[ORDER, MORE]);
    assert!(its.turn().ended.is_none(), "it goes on");
    its.is_by(By::Coordinator, true);
    assert!(its.record().ordered.unwrap() >= wrote && !its.talks());
    // Now it's owed.
    its.is_sent_back(json!({}));
    its.stops(json!({}));

    its.prompt(ORDER);
    told(&its, &[(MORE, true)]);
    let answer = json!({"answers": {"Which color?": "green"}});
    is_given(&its, "PostToolUse", json!({"tool_name": "AskUserQuestion", "tool_response": answer}), &[MORE]);
    // The coordinator can't have known that answer yet.
    assert_eq!(its.record().answers.len(), 1);
    its.is_by(By::Coordinator, true);

    let its = lead();
    told(&its, &[(ORDER, true)]);
    is_given(&its, "UserPromptSubmit", json!({"prompt": ITSELF}), &[ORDER]);
    assert!(its.record().owed && !its.talks());
}

/// The user wrote after that, so their word counts.
#[test]
fn it_counts_from_when_it_was_told() {
    let its = lead();
    told(&its, &[(ORDER, true)]);
    is_given(&its, "UserPromptSubmit", json!({"prompt": "leave it"}), &[ORDER]);
    its.is_by(By::User, false);
    assert!(its.talks());
    let its = lead();
    its.prompt(ORDER);
    told(&its, &[(MORE, true)]);
    its.w.passes(1);
    its.change(|record| record.user_wrote = Some(record.ordered.unwrap() + 60.0));
    is_given(&its, "Stop", json!({}), &[MORE]);
    assert!(!its.record().owed && its.talks());
    its.stops(json!({}));
}

/// An error or Esc ends the turn whatever the hook says, and what a subagent does is none of its.
#[test]
fn it_isnt_given_where_nobody_would_read_it() {
    for (name, more) in [
        ("StopFailure", json!({"error": "rate_limit"})),
        ("Interrupt", json!({})),
        ("SessionEnd", json!({"reason": "prompt_input_exit"})),
        ("SessionStart", json!({"source": "clear"})),
        ("Stop", json!({"agent_id": "a1"})),
    ] {
        let its = lead();
        its.prompt(ORDER);
        told(&its, &[(MORE, true)]);
        its.is_told(name, more);
        assert_eq!(unread(&its), [(1, true)], "{name}");
    }
}

/// Its pane takes one after the other. So if a later one came, the one before never will.
#[test]
fn one_that_was_lost_on_its_way_comes_with_the_next() {
    let its = lead();
    told(&its, &[(MORE, false), (ORDER, false), (MORE, false)]);
    is_given_but_the_last(&its);
    // As it's typed there, it could still come. Nor is it given at the end of a turn: Claude Code can still have it.
    its.stops_after_handing_over();
    assert_eq!(unread(&its), [(3, false)]);
}

#[track_caller]
fn is_given_but_the_last(its: &Its) {
    let Then::Say(answer) = its.event("UserPromptSubmit", json!({"prompt": ORDER})) else { panic!("it's given nothing") };
    assert_eq!(answer["hookSpecificOutput"]["additionalContext"], format!("{KEPT}\n\n{MORE}"));
    assert_eq!(unread(its), [(3, false)]);
}

impl Its {
    fn stops_after_handing_over(&self) {
        self.hands_over();
        self.stops(json!({}));
    }
}

#[test]
fn a_new_start_loses_what_was_typed_but_not_what_it_said() {
    let its = lead();
    its.prompt(ORDER);
    told(&its, &[(MORE, false)]);
    its.starts("resume");
    assert_eq!(unread(&its), [(1, true)]);
    its.starts("clear");
    is_given(&its, "UserPromptSubmit", json!({"prompt": "hi"}), &[MORE]);
    // A new lead of that name has nothing to do with what the one before was told.
    told(&its, &[(MORE, true)]);
    its.stops_after(ORDER);
    told(&its, &[(MORE, true)]);
    its.starts("startup");
    assert_eq!(its.record().orders, []);
}

impl Its {
    fn stops_after(&self, prompt: &str) {
        self.event("UserPromptSubmit", json!({"prompt": prompt}));
        self.hands_over();
        self.stops(json!({}));
    }
}

/// Its file was marked, as something couldn't be written down.
#[test]
fn what_it_wasnt_told_yet_outlives_a_mark() {
    let its = lead();
    told(&its, &[(ORDER, true)]);
    files::unknown(&its.file);
    is_given(&its, "UserPromptSubmit", json!({"prompt": ITSELF}), &[ORDER]);
}

#[test]
fn a_worker_is_told_by_its_lead() {
    let its = worker();
    told(&its, &[("From your lead: go on", false)]);
    its.prompt("From your lead: go on");
    assert_eq!((unread(&its), its.talks()), (vec![], false));
    its.is_by(By::Lead, true);
}
