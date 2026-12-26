#!/usr/bin/env bash
# The old name of the coh skill's start.sh.
exec "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh/start.sh" "$@"
