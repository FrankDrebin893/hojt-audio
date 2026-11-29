#!/usr/bin/env bash
# Tests scripts/wait-check.sh (issue 515) with stub logs: the exit code 0, 1, 2 and 3 cases.
#
#   scripts/test-wait-check.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if command -v shellcheck > /dev/null; then
    shellcheck "$root/scripts/wait-check.sh" "$root/scripts/test-wait-check.sh"
else
    echo "shellcheck is not installed: skipped (CI runs it)"
fi

wait_check="$root/scripts/wait-check.sh"
export WAIT_CHECK_POLL=1

# run <log> [seconds]: stdout in $out, exit code in $code
run() {
    code=0
    out="$(bash "$wait_check" "$@" 2>&1)" || code=$?
}

printf '== cargo fmt\n== All of CI'"'"'s steps pass\nCHECK DONE rc=0\n' > "$tmp/pass.log"
run "$tmp/pass.log" 3
[[ "$code" == 0 ]] || fail "a finished passing log exits $code, not 0: $out"
[[ "$out" == *"All of CI's steps pass"* ]] || fail "the tail of a passing log is not printed: $out"

printf '== cargo test\ntest broken ... FAILED\nCHECK DONE rc=1\n' > "$tmp/fail.log"
run "$tmp/fail.log" 3
[[ "$code" == 1 ]] || fail "a finished failing log exits $code, not 1: $out"
[[ "$out" == *"FAILED"* ]] || fail "the tail of a failing log is not printed: $out"

# The last line arrives after 2 s, within the limit
echo "== cargo test" > "$tmp/late.log"
(
    sleep 2
    echo "CHECK DONE rc=0" >> "$tmp/late.log"
) &
run "$tmp/late.log" 10
wait
[[ "$code" == 0 ]] || fail "a log that ends within the limit exits $code, not 0: $out"

# A log that never ends gives exit 2 and names the running step
printf '== cargo fmt\n== cargo test --workspace\n' > "$tmp/never.log"
run "$tmp/never.log" 3
[[ "$code" == 2 ]] || fail "a log that never ends exits $code, not 2: $out"
[[ "$out" == "STILL RUNNING: == cargo test --workspace" ]] || fail "STILL RUNNING line is wrong: $out"

run "$tmp/missing.log" 3
[[ "$code" == 3 ]] || fail "a missing log exits $code, not 3: $out"
run
[[ "$code" == 3 ]] || fail "no argument exits $code, not 3: $out"

echo "scripts/test-wait-check.sh: all good"
