#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/ref" "$work/guest"
for dir in ref guest; do
    echo '/** Example overview. */ public class Example {}' >"$work/$dir/Example.java"
done
javac --release 25 -d "$work/classes" tests/fixtures/DocumentationToolProbe.java
jar cfe "$work/app.jar" DocumentationToolProbe -C "$work/classes" .
java -jar "$work/app.jar" "$work/ref" >"$work/ref.txt"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/guest::/data" "$work/app.jar" -- /data >"$work/guest.txt"
diff -u "$work/ref.txt" "$work/guest.txt"
for dir in ref guest; do
    test -s "$work/$dir/task/index.html"
    test -s "$work/$dir/run/index.html"
    grep -q 'Widget overview' "$work/$dir/task/demo/Widget.html"
    grep -q 'Example overview' "$work/$dir/run/Example.html"
done
echo "PASS DocumentationToolProbe (Java 25)"
