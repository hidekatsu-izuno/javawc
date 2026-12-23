#!/usr/bin/env bash
# Keep the annotated beans. Separate callback registration, default provider lookup and delegation.
set -euo pipefail
cd "$(dirname "$0")/.."
repo="${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}"
api="$repo/jakarta/validation/jakarta.validation-api/3.1.1/jakarta.validation-api-3.1.1.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
main=ValidationDynamicElProbe
for mode in standard custom lookup delegated; do
    cp "tests/fixtures/$main.java" "$work/$main.java"
    if [[ $mode != delegated ]]; then
        sed 's/return base.interpolate(\(expr .*\), context, Locale.US);/return \1;/' \
            "tests/fixtures/$main.java" >"$work/$main.java"
        grep -q 'return expr ' "$work/$main.java"
    fi
    case "$mode" in
        standard) sed -i '/config.messageInterpolator(new Delegate/d; /static class Delegate /,/^    }$/d' "$work/$main.java" ;;
        custom) sed -i 's/config.getDefaultMessageInterpolator()/null/' "$work/$main.java" ;;
    esac
    javac --release 17 -cp "$api" -d "$work/$mode" "$work/$main.java"
    jar cfe "$work/$mode.jar" "$main" -C "$work/$mode" .
    target/debug/javawc-cli wasm --java-version 25 "$work/$mode.jar" -o "$work/$mode.wasm"
    printf '%s %s bytes\n' "$mode" "$(wc -c <"$work/$mode.wasm")"
done
