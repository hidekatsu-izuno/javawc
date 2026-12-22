#!/usr/bin/env bash
# Compare launcher diagnostics as well as class initialization and dispatch.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { print $3 }')
version=${version#1.}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/InheritedMainProbe.java
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/main-change/UpdatedMain.java
flags=()
if [[ ${1:-} == --enable-preview ]]; then
    [[ $version == 21 ]]
    flags+=(--enable-preview)
fi
for main in StaticChild InstanceChild NoConstructor AbstractChild DefaultChild HiddenChild InvalidChild InvalidImplementation \
    'MainContainer$Inner' 'MainContainer$AbstractInner' 'MainContainer$Nested' 'MainContainer$OwnMain' \
    ConflictingMain ReabstractedMain UncaughtConflict UncaughtReabstraction; do
    jar cfe "$work/app.jar" "$main" -C "$work/classes" .
    expected=0
    actual=0
    "$java" "${flags[@]}" -jar "$work/app.jar" argument >"$work/jdk.out" 2>"$work/jdk.err" || expected=$?
    "$cli" run --java-version "$version" "${flags[@]}" "$work/app.jar" -- argument >"$work/wc.out" 2>"$work/wc.err" || actual=$?
    diff -u "$work/jdk.out" "$work/wc.out"
    diff -u "$work/jdk.err" "$work/wc.err"
    if [[ $expected != "$actual" ]]; then
        echo "FAIL $main exit status $actual (expected $expected)" >&2
        exit 1
    fi
    echo "PASS $main (Java $version ${flags[*]})"
done
