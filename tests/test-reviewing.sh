#!/usr/bin/env bash
# skills/coh-review/reviewing.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

reviewing="$root/skills/coh-review/reviewing.sh"
# label: the one that the lead's pane has.
label() { jq -r '.tokens.stage // "none"' "$FAKE/agents"; }

a_lead_says_it_for_itself() {
  agent w1 feat-x working
  HERDR_PANE_ID=w1 passes "$reviewing" start
  has "reviewing, for 30 minutes at most"; has "$reviewing end"
  equals "$(label)" reviewing
  called "herdr pane report-metadata w1 --source co-herdr-review --token stage=reviewing --ttl-ms 1800000"
  HERDR_PANE_ID=w1 passes "$reviewing" end
  equals "$(label)" none
}

a_coordinator_says_it_for_its_lead() {
  agent w1 feat-x "done"
  HERDR_PANE_ID=w9 passes "$reviewing" start feat-x
  has "$reviewing end feat-x"
  equals "$(label)" reviewing
  HERDR_PANE_ID=w9 passes "$reviewing" end feat-x
  equals "$(label)" none
}

the_reports_own_labels_stay() {
  agent w1 feat-x working
  jq -c '.tokens = {working: "working · 5m"}' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  HERDR_PANE_ID=w1 passes "$reviewing" start
  equals "$(jq -c .tokens "$FAKE/agents")" '{"working":"working · 5m","stage":"reviewing"}'
  HERDR_PANE_ID=w1 passes "$reviewing" end
  equals "$(jq -c .tokens "$FAKE/agents")" '{"working":"working · 5m"}'
}

a_review_goes_on_where_it_cannot_be_shown() {
  passes "$reviewing" start; has "isn't a herdr pane"
  passes "$reviewing" start feat-gone; has "no agent named feat-gone"
  agent w1 feat-x working; touch "$FAKE/no-labels"   # a herdr from before it had them
  HERDR_PANE_ID=w1 passes "$reviewing" start; has "didn't take the label"
}

it_says_how_it_is_used() {
  exits 2 "$reviewing"; exits 2 "$reviewing" stop; exits 2 "$reviewing" start feat-x more
  not_called herdr
}

check a_lead_says_it_for_itself
check a_coordinator_says_it_for_its_lead
check the_reports_own_labels_stay
check a_review_goes_on_where_it_cannot_be_shown
check it_says_how_it_is_used
finish
