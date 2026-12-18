#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
release=${1:-25}
javac --release "$release" -d "$work/classes" tests/fixtures/JmxClientProbe.java
jar cfe "$work/app.jar" JmxClientProbe -C "$work/classes" .
"${JAVAWC_REFERENCE_JAVA:-java}" -jar "$work/app.jar" >"$work/expected"
target/debug/javawc-cli run --java-version "$release" "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS JmxClientProbe (Java $release)"
