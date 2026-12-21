#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/{FileTypeProvider,FileSystems,FilesLinesClose}Probe.java
probes=(FileTypeProviderProbe)
if ((version >= 20)); then
    javac --release 21 -cp "$work/classes" -d "$work/classes" tests/fixtures/ProviderOptionalProbe.java
    probes+=(ProviderOptionalProbe)
fi
for probe in "${probes[@]}"; do
    jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
    mkdir "$work/$probe.ref" "$work/$probe.out"
    (cd "$work/$probe.ref" && "$java" -jar ../app.jar) >"$work/reference"
    "$cli" run --java-version "$version" --allow-dir "$work/$probe.out::." "$work/app.jar" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $probe (Java $version)"
done
