#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work"/{api,patch,extra,ref/out,guest/out}
echo 'module example.api { exports api; }' >"$work/api/module-info.java"
echo 'package api; public class Value { public static int old() { return 0; } }' >"$work/api/Value.java"
echo 'package api; public class Value { public static int patched() { return 40; } }' >"$work/patch/Value.java"
echo 'package api; public class Extra { public static int add() { return 2; } }' >"$work/extra/Extra.java"
javac --release 25 -d "$work/base" "$work/api/"*.java
jar cf "$work/api.jar" -C "$work/base" .
javac --release 25 -d "$work/replacement" "$work/patch/Value.java"
javac --release 25 -d "$work/addition" "$work/extra/Extra.java"
jar cf "$work/extra.jar" -C "$work/addition" .
javac --release 25 -d "$work/classes" tests/fixtures/ToolsTaskOptionsProbe.java
jar cfe "$work/app.jar" ToolsTaskOptionsProbe -C "$work/classes" .
for side in ref guest; do
    cp "$work/api.jar" "$work/extra.jar" "$work/$side/"
    cp -r "$work/replacement" "$work/$side/patch"
    cat >"$work/$side/Answer.java" <<'JAVA'
public class Answer {
    public static int value() { return api.Value.patched() + api.Extra.add(); }
}
JAVA
done
java -jar "$work/app.jar" "$work/ref" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/guest::/work" "$work/app.jar" -- /work >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'public class Invoke { public static void main(String[] a) { System.out.println(Answer.value()); } }' >"$work/Invoke.java"
javac --release 25 -cp "$work/ref/out" -d "$work/runner" "$work/Invoke.java"
for side in ref guest; do
    jar cfe "$work/$side.jar" Invoke -C "$work/runner" . -C "$work/$side/out" . -C "$work/replacement" . -C "$work/addition" .
done
java -jar "$work/ref.jar" >"$work/expected"
java -jar "$work/guest.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
target/debug/javawc-cli run --java-version 25 "$work/guest.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsTaskOptionsProbe'
