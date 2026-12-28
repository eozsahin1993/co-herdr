#!/usr/bin/env bash
# Have a topic's row in the report say "reviewing", from `start` to `end`:
#
#   reviewing.sh start|end [<lead>]
#
# A lead runs it for itself, around its reviewer, and a coordinator with the lead's name, around its
# final check. It's a label on the lead's pane, as herdr can't tell a review from other work. herdr
# drops it after half an hour, should `end` never come. For a longer review, `start` it again.
#
# A review never waits for this: without herdr it says so, and that's all.
set -euo pipefail
minutes=30

[[ $# -ge 1 && $# -le 2 && ( $1 == start || $1 == end ) ]] || { echo "usage: reviewing.sh start|end [<lead>]" >&2; exit 2; }
lead=${2:-}
skip() { echo "note: the report won't show this review, as $*. Go on without it."; exit 0; }

if [[ -n $lead ]]; then
  pane=$(herdr agent get "$lead" 2>/dev/null | jq -r '.result.agent.pane_id // empty') || true
  [[ -n $pane ]] || skip "herdr has no agent named $lead"
else
  pane=${HERDR_PANE_ID:-}
  [[ -n $pane ]] || skip "this isn't a herdr pane"
fi

# herdr keeps a pane's labels by name. The report's own there are need, first, working and role: see
# dashboard/src/sidebar.rs. This one is the review's alone, and the report only reads it.
label=(--clear-token stage)
[[ $1 == end ]] || label=(--token stage=reviewing --ttl-ms $((minutes * 60000)))
herdr pane report-metadata "$pane" --source co-herdr-review "${label[@]}" >/dev/null 2>&1 || skip "herdr didn't take the label"

if [[ $1 == end ]]; then echo "the report no longer says reviewing"
else echo "the report says reviewing, for $minutes minutes at most. As soon as you have the answer: $0 end${lead:+ $lead}"; fi
