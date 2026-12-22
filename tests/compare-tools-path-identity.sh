#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/input/sub"
printf 'class A {}\n' >"$work/input/A.java"
ln -s A.java "$work/input/Alias.java"
javac --release 25 -d "$work/classes" tests/fixtures/ToolsPathIdentityProbe.java
jar cfe "$work/app.jar" ToolsPathIdentityProbe -C "$work/classes" .
java -jar "$work/app.jar" "$work/input" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/input::/input" "$work/app.jar" -- /input >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsPathIdentityProbe'
