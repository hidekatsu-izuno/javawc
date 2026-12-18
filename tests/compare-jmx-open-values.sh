#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
release=${1:-25}
for probe in JmxOpenValueProbe JmxOpenRecordProbe; do
    if [[ $probe == JmxOpenRecordProbe && $release -lt 21 ]]; then continue; fi
    javac --release "$release" -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    "${JAVAWC_REFERENCE_JAVA:-java}" -jar "$work/app.jar" >"$work/expected"
    target/debug/javawc-cli run --java-version "$release" "$work/app.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ${probe} (Java $release)"
done
