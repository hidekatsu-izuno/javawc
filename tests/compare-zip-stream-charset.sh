#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac -Xlint:-options --release 8 -encoding UTF-8 -d "$work/classes" tests/fixtures/ZipStreamCharsetProbe.java
jar cfe "$work/app.jar" ZipStreamCharsetProbe -C "$work/classes" .
"$java" -Dfile.encoding=UTF-8 -jar "$work/app.jar" >"$work/reference"
"$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
diff -u "$work/reference" "$work/actual"
echo "PASS ZipStreamCharsetProbe (Java $version)"
