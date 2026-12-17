#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probes=(OpenJdkXsltIssues XmlLiteralStylesheetProbe XmlTransformAdaptersProbe XmlTransformStaxProbe XmlStylesheetProbe)
javac --release 8 -Xlint:-options -d "$work/OpenJdkXsltIssues" tests/fixtures/OpenJdkXsltIssues.java
javac --release 8 -Xlint:-options -d "$work/XmlLiteralStylesheetProbe" tests/fixtures/XmlLiteralStylesheetProbe.java
javac --release 8 -Xlint:-options -d "$work/XmlStylesheetProbe" tests/fixtures/XmlStylesheetProbe.java
javac --release 11 -d "$work/XmlTransformAdaptersProbe" tests/fixtures/XmlTransformAdaptersProbe.java
javac --release 8 -Xlint:-options -d "$work/XmlTransformStaxProbe" tests/fixtures/XmlTransformStaxProbe.java
for probe in "${probes[@]}"; do
    jar cfe "$work/$probe.jar" "$probe" -C "$work/$probe" .
done
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    for probe in "${probes[@]}"; do
        if (( release < 11 )) && [[ $probe == XmlTransformAdaptersProbe ]]; then
            echo "SKIP Source.isEmpty requires Java 11 or later"
            continue
        fi
        "$java" -jar "$work/$probe.jar" >"$work/expected"
        "$cli" compile --java-version "$release" "$work/$probe.jar" -o "$work/app.wasm"
        "$cli" run "$work/app.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $release)"
    done
done
