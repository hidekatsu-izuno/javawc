#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/MappedNumericViewsProbe.java
jar cfe "$work/app.jar" MappedNumericViewsProbe -C "$work/classes" .
mkdir "$work/ref" "$work/out"
(cd "$work/ref" && "$java" -jar ../app.jar) >"$work/reference"
"$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" >"$work/actual"
diff -u "$work/reference" "$work/actual"
cmp "$work/ref/views" "$work/out/views"
echo "PASS MappedNumericViewsProbe (Java $version)"
