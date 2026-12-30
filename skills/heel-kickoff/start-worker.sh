#!/usr/bin/env bash
# Open a worker: a session of its own in a new tab of the lead's worktree,
# for a part of the topic that can run beside the lead's own work. Then brief it
# with the heel-watch skill's tell-agent.sh, from worker-brief.md.
#
#   start-worker.sh <tab name> [--model <model>] [--effort <effort>]
#
# Run it as a topic's lead, from its own pane. The tab gets that name, such as
# exporter, tests or research, and the worker is <lead>-<tab name>. It counts toward
# the project's `Workers:` limit, and gets its permission mode and `Worker model:`,
# unless --model or --effort say otherwise for this one.
# It sends no notifications and can't ask the user anything: it asks its lead.
# It can't start workers.
#
# Once this started a lead: coordinators from then still call it with <type>/<slug>, which no tab
# name can be, so that goes on to start-lead.sh. From inside a topic it's refused.
#
# The program does it: dashboard/src/start/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program start-worker "$@"
