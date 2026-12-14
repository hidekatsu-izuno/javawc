#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for probe in ModelVisitorsProbe ModernModelVisitorsProbe; do
    target=8
    if [[ "$probe" == ModernModelVisitorsProbe ]]; then target=17; fi
    javac --release "$target" -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/$probe.jar" "$probe" -C "$work/$probe" .
done
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    for probe in ModelVisitorsProbe ModernModelVisitorsProbe; do
        if [[ "$probe" == ModernModelVisitorsProbe && "$release" -lt 17 ]]; then continue; fi
        "$java" -jar "$work/$probe.jar" >"$work/expected"
        "$cli" compile --java-version "$release" "$work/$probe.jar" -o "$work/probe.wasm"
        "$cli" run "$work/probe.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $release)"
    done
done
