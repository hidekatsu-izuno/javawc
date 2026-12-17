#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
api=${JAVAWC_TAGS_API:-$HOME/.m2/repository/jakarta/servlet/jsp/jstl/jakarta.servlet.jsp.jstl-api/3.0.2/jakarta.servlet.jsp.jstl-api-3.0.2.jar}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 17 -cp "$api" -d "$work/classes" tests/fixtures/JstlResultProbe.java
jar cfe "$work/probe.jar" JstlResultProbe -C "$work/classes" .
"${JAVAWC_REFERENCE_JAVA:-java}" -cp "$api:$work/classes" JstlResultProbe >"$work/expected"
"$cli" compile --java-version 17 "$work/probe.jar" -o "$work/probe.wasm"
"$cli" run "$work/probe.wasm" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS JSTL ResultSupport"
