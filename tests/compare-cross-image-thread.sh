#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
release=21
case ${1:-threads} in
    threads) probe=CrossImageThreadProbe ;;
    scoped) probe=CrossImageScopedValueProbe; release=25 ;;
    locals) probe=CrossImageThreadLocalProbe ;;
    storage)
        # An ordinary JAR without defineClass can still use an auxiliary
        # image to dispatch childValue on an inherited key.
        javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/ThreadLocalProbe.java
        jar cfe "$work/app.jar" ThreadLocalProbe -C "$work/classes" .
        "$java" -jar "$work/app.jar" >"$work/ref"
        "$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run "$work/app.wasm" >"$work/out"
        diff -u "$work/ref" "$work/out"
        echo "PASS ThreadLocalProbe (Java $version)"
        exit 0 ;;
    *) echo "Usage: $0 [threads|locals|scoped|storage]" >&2; exit 2 ;;
esac
javac --release "$release" -d "$work/classes" "tests/fixtures/$probe.java"
mv "$work/classes/imagethread/$probe\$Worker.class" "$work/classes/worker.bin"
jar cfe "$work/app.jar" "imagethread.$probe" -C "$work/classes" .
"$java" -jar "$work/app.jar" parent >"$work/ref" 2>"$work/ref.err"
test ! -s "$work/ref.err"
if [[ $probe == CrossImageScopedValueProbe ]]; then
    diff -u - "$work/ref" <<'EXPECTED'
worker last
worker extra
worker last / worker extra
parent outer
caught parent outer inner
restored parent outer
after parent outer
unbound true true
EXPECTED
elif [[ $probe == CrossImageThreadLocalProbe ]]; then
    diff -u - "$work/ref" <<'EXPECTED'
parent set
parent reverse
parent initial main
explicit null true
parent initial main
isolated true
parent parent child
parent initial worker
parent changed
EXPECTED
else
    test "$(grep -c '^caught .* true java.lang.IllegalArgumentException:' "$work/ref")" -eq 3
    test "$(grep -c '^joined .* TERMINATED$' "$work/ref")" -eq 4
    grep -qx 'task virtual virtual true' "$work/ref"
    grep -qx 'reverse parent java.lang.IllegalStateException: parent' "$work/ref"
fi
"$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/reference.jar"
status=0
"$cli" run "$work/app.wasm" -- parent >"$work/out" 2>"$work/out.err" || status=$?
diff -u "$work/ref.err" "$work/out.err" || status=1
diff -u "$work/ref" "$work/out" || status=1
if (( status )); then exit "$status"; fi
echo "PASS $probe (Java $version)"
