//! What the hook says to the agent.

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

/// Before what it was told and couldn't read in its pane.
pub const KEPT: &str =
    "This was sent to you, but couldn't be typed into your pane, or was lost there. It counts as if it had been typed \
                        now:";

/// To one that is woken.
pub const CUT_OFF: &str = "This session was started again while you were in the middle of what you were asked for. Background jobs \
                           and subagents of yours are gone, and so is a question that the user hadn't answered: ask it again. Look at \
                           what is there, and go on.";
