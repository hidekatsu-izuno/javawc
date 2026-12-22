#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli="$PWD/target/debug/javawc-cli"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work"/{ref,guest}/classes
javac --release 25 -d "$work/app" tests/fixtures/{JavaCompilerTaskProbe,JavaCompilerFileManagerProbe,ForwardingCompilerOutputProbe}.java
for probe in JavaCompilerTaskProbe ForwardingCompilerOutputProbe; do
    jar cfe "$work/app.jar" "$probe" -C "$work/app" .
    (cd "$work/ref" && java -jar "$work/app.jar") >"$work/expected"
    (cd "$work/guest" && "$cli" run --java-version 25 --allow-dir "$work/guest::." "$work/app.jar") >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe"
done
for output in classes/generated/Twice.class classes/generated/Answer.class OutputClass.class; do
    test -s "$work/guest/$output"
done
