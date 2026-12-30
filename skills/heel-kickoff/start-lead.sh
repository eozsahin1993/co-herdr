#!/usr/bin/env bash
# Start the lead of one topic: a new herdr worktree on branch <type>/<slug> from
# the latest default branch, the project's setup run in it, and the lead
# in its first tab, "lead", named <type>-<slug>, which then gets its brief.
#
#   start-lead.sh <type>/<slug> --brief <file> [--base <branch>] [--setup '<command>'] [--model <model>] [--effort <effort>]
#   start-lead.sh <type>/<slug> --again <pane> [--model <model>] [--effort <effort>]
#
# If the project's limit on leads and workers at once (Busy at once) is reached, or others wait for a place already,
# it's queued instead, with all of that: see queue.sh. Once there's a place, start-lead.sh <type>/<slug> is enough.
# Without --brief it can't be kept, and is sent afterwards, with the heel-watch skill's tell-agent.sh.
#
# Run it from inside the repo, from a herdr pane. Worktrees go to
# ~/.herdr/worktrees/<repo>/<type>-<slug>. --setup runs in the new worktree
# before the lead starts, and prints only if it fails, e.g. --setup 'npm ci' or
# --setup 'python3 -m venv .venv && .venv/bin/pip install -r requirements.txt'.
# --model and --effort are for this lead, e.g. opus and xhigh. Without one of them, it's
# as the project's `Lead model:` says, or else the agent's default.
# --again continues the conversation of a lead that has ended, in its worktree and its pane, for example on another
# model. A restart of herdr brings it back that way then.
#
# The program does it: dashboard/src/lead/.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program start-lead "$@"
