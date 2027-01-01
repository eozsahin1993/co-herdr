#!/usr/bin/env bash
# List the worktrees of the topics of the repo you run it in, each marked:
#   done  nothing open: removable
#   read  all of its branch is merged, but its lead has commits in another one that isn't, was cut off or
#         waits for the coordinator, or the user wrote to it or a worker, or one of its conversations is about
#         an open pull request from another branch: only the coordinator can say whether that is settled
#   keep  an open pull request, or one based on its branch, a working or blocked
#         agent or its background job, a pane that shows nothing or can't be read, uncommitted files,
#         a hold, a branch with nothing committed yet, a pull request of its lead's from another branch, or a
#         worker whose file can't be read. Or two of those under "read" at once: a pull request
#         in a conversation, and a lead that isn't through or that the user wrote to, or to a worker
#   ask   commits that are in no merged pull request and not in the default
#         branch: only the user can say they're abandoned. Or nobody can tell whether its lead has another
#         pull request open, as when Claude Code has deleted its conversation. Or a commit or a changed
#         file is only in a temporary folder of its sessions
# and remove the ones you name, each only if it is still "done" or "read" then.
#
#   sweep.sh                          list
#   sweep.sh --remove <topic>...      remove: worktree, its agents, local and remote branch, and the
#                                     temporary folders of its sessions that nothing uses any more.
#                                     A topic is its workspace's id or label, or its branch.
#                                     One stays that the user wrote to since the list or --check last
#                                     told of it, which is branch.<branch>.coordTold in git's config
#   sweep.sh --check <topic>          its verdict, and if it isn't "done", what would be lost
#                                     without it, and the state that --drop takes. Fails then.
#                                     With --but <pane>, that agent doesn't count as working:
#                                     the lead that asks this about its own topic. What the user
#                                     wrote to it doesn't count then, but what they wrote to its workers does
#   sweep.sh --drop <topic> <state>   remove one that isn't "done", once the user has seen what
#                                     --check says and agreed. Never one that is still in use, or
#                                     has changed since: the state is then another. What the user
#                                     writes there doesn't change it, so the result says that
# With HEEL_LEAD_TURN="<pane> <completion_seq>", from cleanup.sh, it leaves a topic alone if herdr
# counts another turn of that agent by now.
#   sweep.sh --remove-done            remove every "done" one whose agents are
#                                     idle, done or gone; for sweep-loop.sh
#
# The main checkout, the worktree you run it from, any coordinator's (a
# workspace labelled coordinator or <name>-coord) and the general session's
# (labelled general) are never listed. Whether something still waits on the
# user (a design to look at, a talk with its lead) is for you to judge before
# naming a worktree to --remove. To keep one from --remove-done too, put a hold on
# its branch, as leads do: topic.sh <branch> hold
# After the list, and after --remove and --drop, it says what can go on or start now: see waiting.sh of heel-watch.
#
# The program does it: dashboard/src/sweep/.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program sweep "$@"
