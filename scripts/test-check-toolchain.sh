#!/usr/bin/env bash
# Tests two things of scripts/check.sh (issue 541), with a fake rustup and a PATH of its own:
#   - the test steps run on the toolchain ci.yml pins (`test-toolchain` prints `+<version>`, or a notice and
#     nothing when rustup lacks it)
#   - the macOS package step is skipped with a notice where `cpio` is missing and CI is not set, and fails
#     (it is not skipped) when CI is set
#
#   scripts/test-check-toolchain.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if command -v shellcheck > /dev/null; then
    shellcheck "$root/scripts/test-check-toolchain.sh"
else
    echo "shellcheck is not installed: skipped (CI runs it)"
fi

pin="$(grep -o 'rust-toolchain@[0-9][0-9.]*' "$root/.github/workflows/ci.yml" | head -1 | cut -d@ -f2)"
[[ -n "$pin" ]] || fail "ci.yml has no pinned toolchain"

# A PATH with only the tools check.sh's two modes need, plus our fake rustup
bin="$tmp/bin"
mkdir -p "$bin"
for tool in bash grep cut head cat dirname env uname id; do
    path="$(command -v "$tool")" || fail "no $tool on this machine"
    ln -s "$path" "$bin/$tool"
done

fake_rustup() {
    # $1: "has" or "lacks" the pinned version
    cat > "$bin/rustup" << EOF
#!/usr/bin/env bash
# fake: rustup run <version> rustc --version
[[ "\$1" == run && "\$2" == "$pin" && "$1" == has ]] && exit 0
exit 1
EOF
    chmod +x "$bin/rustup"
}

check() { env -i PATH="$bin" bash "$root/scripts/check.sh" "$@"; }

# 1. the pinned version is there: the prefix is +<pin>
fake_rustup has
out="$(check test-toolchain 2> "$tmp/err")" || fail "test-toolchain failed with the pin installed"
[[ "$out" == "+$pin" ]] || fail "expected +$pin, got '$out'"
[[ ! -s "$tmp/err" ]] || fail "a notice was printed with the pin installed: $(cat "$tmp/err")"

# 2. it is not: no prefix and a notice naming the version
fake_rustup lacks
out="$(check test-toolchain 2> "$tmp/err")" || fail "test-toolchain failed without the pin"
[[ -z "$out" ]] || fail "expected no prefix, got '$out'"
grep -q "$pin" "$tmp/err" || fail "no notice naming $pin: $(cat "$tmp/err")"

# 3. no cpio, CI unset: skipped with a notice, exit 0
out="$(check macos-pkg-step 2>&1)" || fail "the macOS step stopped without cpio: $out"
[[ "$out" == *"skipped: cpio is not installed"* ]] || fail "no skip notice: $out"

# 4. no cpio, CI set: not skipped (the step runs and fails here, as CI's must)
code=0
out="$(env -i PATH="$bin" CI=1 bash "$root/scripts/check.sh" macos-pkg-step 2>&1)" || code=$?
[[ "$code" != 0 ]] || fail "the macOS step passed without cpio under CI: $out"
[[ "$out" != *"skipped"* ]] || fail "the macOS step was skipped under CI: $out"

echo "scripts/test-check-toolchain.sh: all good"
