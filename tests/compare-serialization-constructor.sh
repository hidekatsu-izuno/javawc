#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XX:-UsePerfData -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes"
# The Java 8 symbol archive omits the internal packages used here.
flags=(--release 11)
if ((release == 8)); then flags=(-source 8 -target 8); fi
javac "${flags[@]}" -Xlint:-options -d "$work/classes" tests/fixtures/SerializationConstructorProbe.java \
    2>"$work/javac.log" || { cat "$work/javac.log" >&2; exit 1; }
jar cfe "$work/probe.jar" SerializationConstructorProbe -C "$work/classes" .
"$java" -XX:-UsePerfData -jar "$work/probe.jar" >"$work/expected"
"$cli" compile --java-version "$release" "$work/probe.jar" -o "$work/probe.wasm"
mv "$work/probe.jar" "$work/original.jar"
"$cli" run "$work/probe.wasm" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS SerializationConstructorProbe (Java $release)"
