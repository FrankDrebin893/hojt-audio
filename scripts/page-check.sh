#!/usr/bin/env bash
# The page (site/) against the work of a session: whether /page has looked at what changed,
# and whether the page's own links hold. Used by the /page skill and by the end-of-session
# hook (.claude/settings.json).
#
#   scripts/page-check.sh            lists what changed since main that the page may describe;
#                                    exits 1 if /page has not looked at it yet, 0 if it has or
#                                    nothing changed
#   scripts/page-check.sh mark       records that /page has looked at what changed as it is now
#   scripts/page-check.sh links      every local link, image, sound and anchor of the pages is
#                                    there, and every download is a zip a release makes
#   scripts/page-check.sh hook       the Claude Code Stop hook: asks for /page once if needed
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# What a player can notice, or what the page links to.
paths=(plugins crates CHANGELOG.md bundler.toml Cargo.toml .github/ISSUE_TEMPLATE NOTICE.md LICENSE site)

base() {
    local main=main
    git rev-parse -q --verify origin/main > /dev/null && main=origin/main
    git merge-base HEAD "$main" 2> /dev/null || git rev-parse HEAD
}

# Files changed since main (committed or not, and new files) under the paths above.
changed() {
    {
        git diff --name-only "$(base)" -- "${paths[@]}" 2> /dev/null
        git ls-files --others --exclude-standard -- "${paths[@]}"
    } | sort -u
}

# One hash for the changes as they are now, so a later edit asks for /page again.
fingerprint() {
    {
        git diff "$(base)" -- "${paths[@]}" 2> /dev/null
        git ls-files --others --exclude-standard -- "${paths[@]}" | while read -r f; do
            echo "$f"
            git hash-object "$f"
        done
    } | git hash-object --stdin
}

marker="$(git rev-parse --git-path page-checked)"

status() {
    local files
    files=$(changed)
    if [ -z "$files" ]; then
        echo "Nothing changed that the page describes."
        return 0
    fi
    if [ -f "$marker" ] && [ "$(cat "$marker")" = "$(fingerprint)" ]; then
        echo "/page has looked at these changes."
        return 0
    fi
    echo "Changed since main, not yet looked at by /page:"
    echo "$files" | sed 's/^/  /'
    return 1
}

links() {
    local page dir bad=0 ref file anchor zip
    for page in site/index.html site/dsp/index.html site/piano/index.html site/resources/index.html site/resources/*/index.html; do
        dir=$(dirname "$page")
        for ref in $(grep -oE '(href|src)="[^"]*"' "$page" | sed -E 's/^(href|src)="//; s/"$//; s/&amp;/\&/g' | sort -u); do
            case "$ref" in
                http://* | https://* | mailto:*)
                    case "$ref" in
                        */hojte-audio/releases/latest/download/*)
                            zip=${ref##*/}
                            if [ "$zip" = "$(sed -n 's/^OutputBaseFilename=//p' installer/hojt-dsp.iss).exe" ] \
                                || [ "$zip" = SHA256SUMS.txt ] \
                                || { [ "$zip" = HojtDSP-linux.zip ] && grep -q 'HojtDSP-linux.zip' scripts/package.sh; } \
                                || { [ "$zip" = HojtDSP-macos.pkg ] && grep -q 'HojtDSP-macos.pkg' installer/macos/build-pkg.sh; }; then
                                : # the installer (installer/hojt-dsp.iss), the checksum file (scripts/checksums.sh), the Linux suite zip (scripts/package.sh) and the macOS package (installer/macos/build-pkg.sh)
                            elif ! grep -q "\"${zip%-*}\"" bundler.toml || ! [[ $zip =~ -(windows|macos|linux)\.zip$ ]]; then
                                echo "$page: download $zip is not an asset a release makes (bundler.toml, scripts/package.sh, installer/hojt-dsp.iss, scripts/checksums.sh)"
                                bad=1
                            fi
                            ;;
                    esac
                    ;;
                \#*)
                    anchor=${ref#\#}
                    if ! grep -q "id=\"$anchor\"" "$page"; then
                        echo "$page: anchor #$anchor has no element with that id"
                        bad=1
                    fi
                    ;;
                *)
                    file=$(realpath -m "$dir/${ref%%#*}")
                    anchor=${ref#*#}
                    [ -d "$file" ] && file=$file/index.html
                    if [ ! -e "$file" ]; then
                        echo "$page: $ref is not in site/"
                        bad=1
                    elif [ "$anchor" != "$ref" ] && ! grep -q "id=\"$anchor\"" "$file"; then
                        echo "$page: $ref has no element with that id"
                        bad=1
                    fi
                    ;;
            esac
        done
    done
    [ $bad = 0 ] && echo "Every link of the pages holds."
    return $bad
}

case "${1:-}" in
    "") status ;;
    mark)
        fingerprint > "$marker"
        echo "Marked: /page has looked at the changes as they are now."
        ;;
    links) links ;;
    hook)
        input=$(cat)
        # Judge the work tree the session is in (the hook input's `cwd`), not this script's own checkout: a session in
        # a worktree has the main checkout as its project directory, which may hold other, unpushed commits
        dir=$(sed -nE 's/.*"cwd" *: *"(([^"\\]|\\.)*)".*/\1/p' <<< "$input" | head -1)
        dir=${dir//\\\\//}
        if [ -n "$dir" ] && top=$(git -C "$dir" rev-parse --show-toplevel 2> /dev/null); then
            cd "$top"
            marker="$(git rev-parse --git-path page-checked)"
        fi
        # Asked once already in this stop: let the session end, so a hook never loops.
        if echo "$input" | grep -qE '"stop_hook_active"[[:space:]]*:[[:space:]]*true'; then
            exit 0
        fi
        if ! out=$(status); then
            reason="This session changed what the page (site/) may describe. Before ending, run the /page skill: bring site/dsp/index.html up to date with what is released, make sure CHANGELOG.md says what is not, and finish with scripts/page-check.sh mark. ${out//$'\n'/ }"
            reason=${reason//\\/\\\\}
            reason=${reason//\"/\\\"}
            printf '{"decision": "block", "reason": "%s"}\n' "$reason"
        fi
        exit 0
        ;;
    *)
        echo "usage: scripts/page-check.sh [mark|links|hook]" >&2
        exit 2
        ;;
esac
