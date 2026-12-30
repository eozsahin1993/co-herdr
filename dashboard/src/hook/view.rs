//! What the hook says to the agent.

use super::logic::Word;

/// To one that is sent back, given where handover.sh is. As a note, which also has its turn go on: a refusal would look like an error
/// in its pane.
pub fn sent_back(handover: &str) -> String {
    format!(
        "The coordinator waits for this topic, and only hears what you hand over at the end of a turn: an earlier handover no longer \
         counts once you had another turn or commit. Run {handover} ready, answered or stuck: without anything else it says what each \
         needs. Then end your turn with your report in plain words again, as the user reads it here. If you aren't finished, go on. If \
         the user has to decide something, ask with the AskUserQuestion tool."
    )
}

/// What it was told and couldn't read in its pane, in the order in which it was told all of that. It must not take an older word for the
/// newest one, only because it reads that last.
pub fn kept(words: &[Word]) -> String {
    let line = |(n, word): (usize, &Word)| {
        let what = match word {
            Word::New(at, text) => format!("told at {at}, and new to you:\n{text}"),
            Word::Here(at, start) => format!("told at {at}, and in the prompt that this comes with. It begins with {start}"),
            Word::Known(at, text) => format!("told at {at}, and you should have it already:\n{text}"),
            Word::Answered(line) => format!("{line}. You should have that already"),
            Word::Wrote(at) => format!("what the user had written to you by {at}, if anything. You should have that already"),
            Word::Prompt => "the prompt that this comes with".to_owned(),
            Word::Rest => "what else is in the prompt that this comes with".to_owned(),
            Word::Answer => "the user's answer that this comes with".to_owned(),
            Word::Own => {
                "the prompt that this comes with. It came by itself, so all of the others take precedence over it".to_owned()
            }
        };
        format!("\n\n{}. {what}", n + 1)
    };
    let lines: String = words.iter().enumerate().map(line).collect();
    format!(
        "What you were told doesn't reach you in the order in which it was told: some of it had to wait, or was lost in your pane. Here is \
         that order, the oldest first. What is new to you counts like a prompt. But where two of these differ, the later one counts, \
         and what the user has said, also through the coordinator, counts before anything else, whenever they said it.{lines}"
    )
}

/// To one that is woken.
pub const CUT_OFF: &str = "This session was started again while you were in the middle of what you were asked for. Background jobs \
                           and subagents of yours are gone, and so is a question that the user hadn't answered: ask it again. Look at \
                           what is there, and go on.";
