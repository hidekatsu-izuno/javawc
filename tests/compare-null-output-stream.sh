#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work/classes" tests/fixtures/NullOutputStreamProbe.java
jar cfe "$work/app.jar" NullOutputStreamProbe -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/ref"
"$cli" run --java-version "$version" "$work/app.jar" >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS NullOutputStreamProbe (Java $version)"
