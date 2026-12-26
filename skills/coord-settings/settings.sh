#!/usr/bin/env bash
# The old name of the coh-settings skill's settings.sh, for sessions from before the change.
exec "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh-settings/settings.sh" "$@"
