#!/usr/bin/env bash
# With no arguments, run only the current release. Pass 8 11 17 21 25 for all targets.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- 25; fi
for release in "$@"; do
    probes=(XPathProbe XmlDatatypeProbe XmlDatatypeCalendarProbe XmlDatatypePrecisionProbe JgssProbe)
    # XPathTypedProbe uses XPathFactory.setProperty, available since Java 18.
    if (( release >= 18 )); then probes+=(XPathTypedProbe); fi
    for probe in "${probes[@]}"; do
        classes="$work/$release/$probe"
        javac --release "$release" -d "$classes" "tests/fixtures/$probe.java"
        jar cfe "$work/app.jar" "$probe" -C "$classes" .
        "$java" -jar "$work/app.jar" >"$work/expected"
        "$cli" compile --java-version "$release" "$work/app.jar" -o "$work/$probe.wasm"
        "$cli" run "$work/$probe.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $release)"
    done
done
