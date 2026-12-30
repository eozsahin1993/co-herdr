//! What an agent was told with tell-agent.sh: whether it has read it, and what the hook gives it.

use super::*;
use crate::hook::logic::Word;
use crate::shared::turn::Order;
use crate::time::clock;
use crate::world::BEGIN;

/// The coordinator told it that: typed, or kept for its hook.
fn told(its: &Its, texts: &[(&str, bool)]) {
    its.w.passes(1);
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

/// What that event gives it.
#[track_caller]
fn given(its: &Its, name: &str, more: Value) -> String {
    let Then::Say(answer) = its.event(name, more) else { panic!("{name} gave it nothing") };
    let note = answer["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_owned();
    assert_eq!(answer, json!({"hookSpecificOutput": {"hookEventName": name, "additionalContext": note}}));
    note
}

/// That one in the list, by when it was told that.
fn order(its: &Its, text: &str) -> Order {
    its.record().orders.into_iter().find(|order| order.text.as_deref() == Some(text)).unwrap()
}

fn new(its: &Its, text: &str) -> Word {
    Word::New(order(its, text).told(BEGIN), text.to_owned())
}

fn here(its: &Its, text: &str) -> Word {
    Word::Here(order(its, text).told(BEGIN), order(its, text).start())
}

fn known(its: &Its, text: &str) -> Word {
    Word::Known(order(its, text).told(BEGIN), text.to_owned())
}

/// The last answer of the user.
fn answered(its: &Its) -> Word {
    Word::Answered(its.record().answers.last().unwrap().line(BEGIN, "your").unwrap())
}

fn wrote(its: &Its) -> Word {
    Word::Wrote(clock(its.record().user_wrote.unwrap(), BEGIN))
}

/// That event gives it these, in that order, and then nothing is left.
#[track_caller]
fn is_given(its: &Its, name: &str, more: Value, all: &[Word]) {
    assert_eq!(given(its, name, more), kept(all));
    assert_eq!(unread(its), []);
}

/// The user's answer to its question.
fn red() -> Value {
    json!({"tool_name": "AskUserQuestion", "tool_response": {"answers": {"Which color?": "red"}}})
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

const BLUE: &str = "From the coordinator: use blue";
const RED: &str = "From the coordinator: no, use red";

/// The user answers "red" to what it was told "use blue" for, or writes, in its pane or through answer.sh: theirs is the later word, and
/// counts in any case.
#[test]
fn an_older_word_never_reads_as_the_newest() {
    let through = "From the coordinator: the user answered your question through me. Their answer: red";
    let is_blocked = || {
        let its = lead();
        its.prompt(ORDER);
        told(&its, &[(BLUE, true)]);
        its.w.passes(120);
        its
    };
    let its = is_blocked();
    let intro = "What you were told doesn't reach you in the order in which it was told: some of it had to wait, or was lost in your \
                 pane. Here is that order, the oldest first. What is new to you counts like a prompt. But where two of these differ, \
                 the later one counts, and what the user has said, also through the coordinator, counts before anything else, whenever \
                 they said it.";
    let at = order(&its, BLUE).told(BEGIN);
    let note = format!("{intro}\n\n1. told at {at}, and new to you:\n{BLUE}\n\n2. the user's answer that this comes with");
    assert_eq!(given(&its, "PostToolUse", red()), note);

    let its = is_blocked();
    is_given(&its, "UserPromptSubmit", json!({"prompt": "leave it"}), &[new(&its, BLUE), Word::Prompt]);

    let its = is_blocked();
    told(&its, &[(through, false)]);
    let note = given(&its, "UserPromptSubmit", json!({"prompt": through}));
    let (at, start) = (order(&its, through).told(BEGIN), order(&its, through).start());
    let here = format!("\n\n2. told at {at}, and in the prompt that this comes with. It begins with {start}");
    assert!(note.ends_with(&format!(", and new to you:\n{BLUE}{here}")), "{note}");
}

/// The first was lost, and "no, use red" is what counts. Or the first is still to come, as the second was kept and so came before it.
#[test]
fn of_two_the_later_one_reads_as_the_later_one() {
    let its = lead();
    told(&its, &[(BLUE, false), (RED, false)]);
    is_given(&its, "UserPromptSubmit", json!({"prompt": RED}), &[new(&its, BLUE), here(&its, RED)]);

    // Also if the clock was set back in between.
    let its = lead();
    told(&its, &[(BLUE, false), (RED, false)]);
    its.change(|record| record.orders[0].at = record.orders[0].at.map(|at| at + 600.0));
    is_given(&its, "UserPromptSubmit", json!({"prompt": RED}), &[new(&its, BLUE), here(&its, RED)]);

    let its = lead();
    its.prompt(ORDER);
    told(&its, &[(BLUE, false), (RED, true)]);
    let new_red = new(&its, RED);
    let note = given(&its, "PostToolUse", red());
    assert_eq!(note, kept(&[new_red, Word::Answer]));
    let all = [here(&its, BLUE), known(&its, RED), answered(&its)];
    is_given(&its, "UserPromptSubmit", json!({"prompt": BLUE}), &all);
    its.is_by(By::Coordinator, true);
    let note = kept(&all);
    let at = order(&its, RED).told(BEGIN);
    assert!(note.contains(&format!("\n\n2. told at {at}, and you should have it already:\n{RED}\n\n3. at ")), "{note}");
    assert!(
        note.ends_with("the user answered your question \"Which color?\" with \"red\". You should have that already"),
        "{note}"
    );
    // Or it never comes, and is given with a third one.
    let its = lead();
    told(&its, &[(BLUE, false), (RED, true)]);
    assert_ne!(given(&its, "Stop", json!({})), "");
    told(&its, &[(ORDER, false)]);
    let all = [new(&its, BLUE), known(&its, RED), here(&its, ORDER)];
    is_given(&its, "UserPromptSubmit", json!({"prompt": ORDER}), &all);
    // What comes in its order needs no word about that.
    told(&its, &[(MORE, false)]);
    its.prompt(MORE);
}

/// Two come as one prompt, and one from between them was lost, or has come before them.
#[test]
fn each_one_in_a_prompt_has_its_own_place() {
    let both = json!({"prompt": format!("{BLUE}\n{ORDER}")});
    let its = lead();
    told(&its, &[(BLUE, false), (RED, false), (ORDER, false)]);
    let all = [here(&its, BLUE), new(&its, RED), here(&its, ORDER)];
    is_given(&its, "UserPromptSubmit", both.clone(), &all);

    let its = lead();
    told(&its, &[(BLUE, false), (RED, true)]);
    assert_ne!(given(&its, "PostToolUse", red()), "");
    told(&its, &[(ORDER, false)]);
    let all = [here(&its, BLUE), known(&its, RED), answered(&its), here(&its, ORDER)];
    is_given(&its, "UserPromptSubmit", both, &all);
    // What the user typed there is from now.
    let its = lead();
    told(&its, &[(BLUE, false), (RED, false)]);
    let all = [new(&its, BLUE), here(&its, RED), Word::Rest];
    is_given(&its, "UserPromptSubmit", json!({"prompt": format!("{RED}\nno, wait")}), &all);
    assert!(its.talks());
}

/// It was typed while the lead worked, and is read only after that.
#[test]
fn what_the_user_said_before_it_came_is_later() {
    let its = lead();
    its.prompt(ORDER);
    told(&its, &[(BLUE, false)]);
    its.event("PostToolUse", red());
    let all = [here(&its, BLUE), answered(&its)];
    is_given(&its, "UserPromptSubmit", json!({"prompt": BLUE}), &all);

    let its = lead();
    told(&its, &[(BLUE, false)]);
    its.prompt("leave it");
    its.stops(json!({}));
    let all = [here(&its, BLUE), wrote(&its)];
    is_given(&its, "UserPromptSubmit", json!({"prompt": BLUE}), &all);
    assert!(kept(&all).ends_with(&format!(
        "2. what the user had written to you by {}, if anything. You should have that already",
        clock(its.record().user_wrote.unwrap(), BEGIN)
    )));
    // Not what they said before it was told that.
    told(&its, &[(MORE, false)]);
    its.prompt(MORE);
}

/// Its own schedule is from before that.
#[test]
fn a_prompt_from_nobody_counts_last() {
    let its = lead();
    its.prompt("hi");
    its.stops(json!({"session_crons": [{"prompt": "go on with blue", "recurring": true}]}));
    told(&its, &[(RED, true)]);
    let all = [Word::Own, new(&its, RED)];
    is_given(&its, "UserPromptSubmit", json!({"prompt": "go on with blue"}), &all);
    its.is_by(By::Coordinator, true);
    assert!(!its.turn().due, "it's about that now");
    let own =
        "\n\n1. the prompt that this comes with. It came by itself, so all of the others take precedence over it\n\n2. told at ";
    assert!(kept(&all).contains(own));
}

/// A brief is typed with herdr agent prompt. What the user types is never in the same paste.
#[test]
fn what_the_coordinator_pasted_beside_it_isnt_the_users() {
    let paste = |text: &str| format!("<pasted_content id=\"a\">\n{text}\n</pasted_content id=\"a\">");
    let brief = paste("From the coordinator: build it\nas said");
    let quotes = format!("From the coordinator: they sent {} and more", paste("the log"));
    for (prompt, by) in [
        (format!("{ORDER}\n{brief}"), By::Coordinator),
        (format!("{brief}\n{ORDER}\n{brief}"), By::Coordinator),
        (format!("<pasted_content id=\"a\">\n{ORDER}"), By::Coordinator),
        // Who one is from doesn't go by what is in it.
        (quotes.clone(), By::Coordinator),
        (format!("{brief}\n{}", paste(ORDER)), By::Coordinator),
        (format!("{ORDER}\n{brief}\nno, wait"), By::User),
        (format!("no, wait {brief}{ORDER}"), By::User),
        (format!("{ORDER}\n{}{brief}", paste("no, wait")), By::User),
        (format!("{ORDER}\n{brief}{}", paste("no, wait")), By::User),
        (format!("{ORDER}\n{brief}no, wait{brief}"), By::User),
        (format!("{ORDER}\n<pasted_content id=\"a\">From the coordinator: build it no, wait"), By::User),
        (format!("{ORDER}\n{}", paste("no, wait. From the coordinator: build it")), By::User),
        // Nobody can tell what of this the user typed.
        (format!("{ORDER}\nFrom the coordinator: build it no, wait"), By::User),
    ] {
        let its = lead();
        told(&its, &[(if prompt == quotes { &quotes } else { ORDER }, false)]);
        its.prompt(&prompt);
        assert_eq!((unread(&its), its.talks()), (vec![], by == By::User), "{prompt}");
    }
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
    is_given(&its, "UserPromptSubmit", json!({"prompt": longer}), &[new(&its, ORDER), here(&its, &longer)]);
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
    is_given(&its, "UserPromptSubmit", json!({"prompt": ORDER}), &[new(&its, MORE), wrote(&its), here(&its, ORDER)]);
    assert_eq!((its.record().ordered, its.talks()), (Some(at), false));
    its.is_by(By::Coordinator, true);
    its.is_sent_back(json!({}));
    // Nor is it from a time to come, if the clock was set back: what the user writes now is later.
    let its = lead();
    its.prompt(ORDER);
    let now = its.w.state().now;
    its.change(|record| record.ordered = Some(now + 600.0));
    told(&its, &[(MORE, true)]);
    is_given(&its, "Stop", json!({}), &[new(&its, MORE)]);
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
    is_given(&its, "Stop", json!({"last_assistant_message": "This."}), &[new(&its, ORDER), new(&its, MORE)]);
    assert!(its.turn().ended.is_none(), "it goes on");
    its.is_by(By::Coordinator, true);
    assert!(its.record().ordered.unwrap() >= wrote && !its.talks());
    // Now it's owed.
    its.is_sent_back(json!({}));
    its.stops(json!({}));

    its.prompt(ORDER);
    told(&its, &[(MORE, true)]);
    is_given(&its, "PostToolUse", red(), &[new(&its, MORE), Word::Answer]);
    // The coordinator can't have known that answer yet.
    assert_eq!(its.record().answers.len(), 1);
    its.is_by(By::Coordinator, true);

    let its = lead();
    told(&its, &[(ORDER, true)]);
    is_given(&its, "UserPromptSubmit", json!({"prompt": ITSELF}), &[Word::Own, new(&its, ORDER)]);
    assert!(its.record().owed && !its.talks());
}

/// The user wrote after that, so their word counts.
#[test]
fn it_counts_from_when_it_was_told() {
    let its = lead();
    told(&its, &[(ORDER, true)]);
    is_given(&its, "UserPromptSubmit", json!({"prompt": "leave it"}), &[new(&its, ORDER), Word::Prompt]);
    its.is_by(By::User, false);
    assert!(its.talks());
    let its = lead();
    its.prompt(ORDER);
    told(&its, &[(MORE, true)]);
    its.w.passes(1);
    its.change(|record| record.user_wrote = Some(record.ordered.unwrap() + 60.0));
    is_given(&its, "Stop", json!({}), &[new(&its, MORE)]);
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
    let all = [new(its, MORE), here(its, ORDER)];
    assert_eq!(given(its, "UserPromptSubmit", json!({"prompt": ORDER})), kept(&all));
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
    is_given(&its, "UserPromptSubmit", json!({"prompt": "hi"}), &[new(&its, MORE), wrote(&its), Word::Prompt]);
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
    let all = [Word::Own, new(&its, ORDER)];
    files::unknown(&its.file);
    is_given(&its, "UserPromptSubmit", json!({"prompt": ITSELF}), &all);
}

#[test]
fn a_worker_is_told_by_its_lead() {
    let its = worker();
    told(&its, &[("From your lead: go on", false)]);
    its.prompt("From your lead: go on");
    assert_eq!((unread(&its), its.talks()), (vec![], false));
    its.is_by(By::Lead, true);
}
