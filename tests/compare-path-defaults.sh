#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/PathReleaseProbe.java
probes=(PathReleaseProbe)
if ((version >= 11)); then
    javac --release 11 -d "$work/classes" tests/fixtures/{PathDefaults,FileSystems,FilesLinesClose}Probe.java
    probes+=(PathDefaultsProbe)
fi
if ((version >= 22)); then
    javac --release 22 -cp "$work/classes" -d "$work/classes" tests/fixtures/ResolveManyProbe.java
    probes+=(ResolveManyProbe)
fi
for probe in "${probes[@]}"; do
    jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
    "$java" -jar "$work/app.jar" >"$work/reference"
    "$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $probe (Java $version)"
done
