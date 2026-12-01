#!/usr/bin/env bash
# Waits for a gate started in the background (issue 515): one command a builder repeats, so a gate is never waited
# on by a Monitor that can end the turn.
#
#   scripts/wait-check.sh <log> [seconds]
#
# Polls <log> every 10 s for the `CHECK DONE` line of scripts/check.sh, then prints the last 12 lines of the log.
# Exit codes: 0 `CHECK DONE rc=0` (a pass), 1 any other rc, 2 still running after [seconds] (default 540, under the
# Bash tool's 10 minute limit): it prints `STILL RUNNING: <last == step line>`, call it again, 3 the log does not exist.
set -euo pipefail

log="${1:-}"
limit="${2:-540}"

if [[ -z "$log" || ! -f "$log" ]]; then
    echo "wait-check.sh: no log file at '$log' (start the gate in the background first)" >&2
    exit 3
fi

start=$SECONDS
while ! grep -q 'CHECK DONE' "$log"; do
    if ((SECONDS - start >= limit)); then
        echo "STILL RUNNING: $(grep '^== ' "$log" | tail -n 1)"
        exit 2
    fi
    sleep "${WAIT_CHECK_POLL:-10}"
done

tail -n 12 "$log"
if grep -q '^CHECK DONE rc=0$' "$log"; then
    exit 0
fi
exit 1
