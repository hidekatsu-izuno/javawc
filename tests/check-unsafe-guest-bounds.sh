#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac -source 8 -target 8 -Xlint:-options -d "$work/classes" tests/fixtures/UnsafeGuestBoundsProbe.java \
    2>"$work/javac.log" || { cat "$work/javac.log" >&2; exit 1; }
jar cfe "$work/bounds.jar" UnsafeGuestBoundsProbe -C "$work/classes" .
for release in 8 25; do
    "$cli" run --java-version "$release" "$work/bounds.jar" >"$work/actual"
    grep -qx 'guest bounds passed' "$work/actual"
    echo "PASS UnsafeGuestBoundsProbe (guest $release)"
done
