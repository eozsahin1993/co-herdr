# shellcheck shell=bash
# Sourced by wait-worker.sh, quiet.sh and the cleanup skill's sweep.sh, so all
# three agree on what a running background job looks like.

# shows_background_job: whether the Claude Code screen on stdin shows a
# background job still running: a worker can be idle while its long job runs.
# Only the footer counts, the lines right under the input box, as in
# "auto mode on · 1 shell · ↓ to manage". The same words higher up may be a test,
# a diff, or an earlier turn's "done" line, long out of date.
shows_background_job() {
  awk '
    index($0, "──────────") == 1 { footer = ""; below = 1; next }
    /^[[:space:]]*$/ { below = 0 }
    below { footer = footer $0 "\n" }
    END { printf "%s", footer }' |
    grep -E '(^ *|· |, )[0-9]+ (shells?|monitors?|MCP tasks?|background (tasks?|agents?|dynamic workflows?))( *$| ·|,)' >/dev/null
}
