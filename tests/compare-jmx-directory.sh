#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 25 -d "$work/classes" tests/fixtures/{JmxDirectoryProbe,JmxLoadingProbe,JmxConnectorClientProbe,JmxRmiServerProbe}.java
jar cfe "$work/app.jar" JmxDirectoryProbe -C "$work/classes" .
"${UNJW_REFERENCE_JAVA:-java}" -jar "$work/app.jar" >"$work/expected"
"${UNJW_CLI:-target/debug/unjw}" run --java-version 25 "$work/app.jar" >"$work/actual" || {
    diff -u "$work/expected" "$work/actual" || true
    exit 1
}
diff -u "$work/expected" "$work/actual"
echo 'PASS JmxDirectoryProbe (Java 25)'
