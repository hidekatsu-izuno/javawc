#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case "$release" in
    17) main=RandomDeprecatedProbe ;;
    21|25) main=RandomWrapperProbe ;;
    *) echo "RandomGenerator requires Java 17 or later" >&2; exit 1 ;;
esac
javac --release "$release" -d "$work/classes" "tests/fixtures/$main.java"
jar cfe "$work/probe.jar" "$main" -C "$work/classes" .
"$java" -jar "$work/probe.jar" >"$work/expected"
"$cli" compile --java-version "$release" "$work/probe.jar" -o "$work/probe.wasm"
"$cli" run "$work/probe.wasm" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS $main (Java $release)"
