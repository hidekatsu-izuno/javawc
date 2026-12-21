#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes" "$work/ref" "$work/out"
# javac --release 8 hides the nonstandard com.sun.nio.file classes.
javac -source 8 -target 8 -Xlint:-options -d "$work/classes" tests/fixtures/ExtendedWatchProbe.java \
    2>"$work/javac.log" || { cat "$work/javac.log" >&2; exit 1; }
jar cfe "$work/app.jar" ExtendedWatchProbe -C "$work/classes" .
(cd "$work/ref" && timeout 30 "$java" -XX:-UsePerfData -jar ../app.jar) >"$work/reference"
timeout 90 "$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" >"$work/actual"
diff -u "$work/reference" "$work/actual"
echo "PASS ExtendedWatchProbe (Java $version)"
