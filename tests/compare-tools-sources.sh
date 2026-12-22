#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
input="$work/input"
mkdir -p "$input"/{main/demo.mod,generated/demo.mod/demo,generated/missing.mod,override/demo}
mkdir -p "$input/tree/demo.mod"/{src,gen/demo,extra}
printf 'module demo.mod {}' >"$input/main/demo.mod/module-info.java"
cp "$input/main/demo.mod/module-info.java" "$input/tree/demo.mod/src/"
printf '// generated' >"$input/generated/demo.mod/demo/Generated.java"
printf '// generated in tree' >"$input/tree/demo.mod/gen/demo/Generated.java"
printf '// override' >"$input/override/demo/Generated.java"
javac --release 25 -d "$work/classes" tests/fixtures/ToolsSourcesProbe.java
jar cfe "$work/app.jar" ToolsSourcesProbe -C "$work/classes" .
java -jar "$work/app.jar" "$input" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$input::/input" "$work/app.jar" -- /input >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsSourcesProbe'
