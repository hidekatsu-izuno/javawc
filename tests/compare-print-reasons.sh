#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work/classes" tests/fixtures/PrintReasonsProbe.java
jar cfe "$work/app.jar" PrintReasonsProbe -C "$work/classes" .
java -Djava.awt.headless=true -jar "$work/app.jar" >"$work/expected"
target/debug/javawc-cli run --java-version 25 -Djava.awt.headless=true "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS PrintReasonsProbe'
