#!/usr/bin/env bash
# Releases of Heel. Pushing a version's tag, such as v0.1.0, runs this in CI
# (.github/workflows/release.yml). Only `publish` changes anything. tools/src/release.rs does it.
#
#   release.sh check <tag>             may this tag become a release? Says why not
#   release.sh notes <tag> [<commit>]  its notes, to see them before the tag is there: for that
#                                      commit, or HEAD
#   release.sh start                   on a Mac with Apple silicon: do both Mac programs start?
#   release.sh publish <tag>           create the release on GitHub
exec "$(dirname "$0")/../tools/run.sh" release "$@"
