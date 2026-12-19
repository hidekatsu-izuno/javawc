#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then
    set -- SwitchBootstrapProbe BufferPoolProbe ReflectDeclarationsProbe StringConcatFactoryProbe ModuleCompositionProbe ModuleTextProbe
fi
failed=0
for probe in "$@"; do
    classes="$work/$probe"
    javac --release 25 -d "$classes" "tests/fixtures/$probe.java"
    jar cfe "$classes.jar" "$probe" -C "$classes" .
    java -jar "$classes.jar" >"$work/expected"
    if target/debug/javawc-cli run --java-version 25 "$classes.jar" >"$work/actual" &&
       diff -u "$work/expected" "$work/actual"; then
        echo "PASS $probe"
    else
        echo "FAIL $probe" >&2
        failed=1
    fi
done
exit "$failed"
