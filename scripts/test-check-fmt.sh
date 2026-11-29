#!/usr/bin/env bash
# Tests `scripts/check.sh fmt` (issue 518): it formats a misformatted file in a temporary workspace, after which
# the check passes; an unknown mode still prints the usage line, which names fmt.
#
#   scripts/test-check-fmt.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if command -v shellcheck > /dev/null; then
    shellcheck "$root/scripts/test-check-fmt.sh"
else
    echo "shellcheck is not installed: skipped (CI runs it)"
fi

# A temporary workspace with its own copy of the script and ci.yml (the script finds its root from its own path)
mkdir -p "$tmp/ws/scripts" "$tmp/ws/.github/workflows" "$tmp/ws/src"
cp "$root/scripts/check.sh" "$tmp/ws/scripts/check.sh"
cp "$root/.github/workflows/ci.yml" "$tmp/ws/.github/workflows/ci.yml"
cat > "$tmp/ws/Cargo.toml" << 'EOF'
[package]
name = "fmt_probe"
version = "0.0.0"
edition = "2021"
EOF
printf 'fn   main( ) {   let x=1;   let _y = x+1; }\n' > "$tmp/ws/src/main.rs"
before="$(cat "$tmp/ws/src/main.rs")"

bash "$tmp/ws/scripts/check.sh" fmt > "$tmp/fmt.log" 2>&1 || fail "check.sh fmt failed: $(cat "$tmp/fmt.log")"
[[ "$(cat "$tmp/ws/src/main.rs")" != "$before" ]] || fail "check.sh fmt left the misformatted file as it was"
(cd "$tmp/ws" && CARGO_TARGET_DIR="$tmp/target" bash scripts/check.sh step cargo fmt --all --check > "$tmp/check.log" 2>&1) ||
    fail "the format check fails after check.sh fmt: $(cat "$tmp/check.log")"

code=0
usage="$(bash "$root/scripts/check.sh" bogus 2>&1)" || code=$?
[[ "$code" == 64 ]] || fail "an unknown mode exits $code, not 64"
[[ "$usage" == *"|fmt]"* ]] || fail "the usage line does not name fmt: $usage"

echo "scripts/test-check-fmt.sh: all good"
