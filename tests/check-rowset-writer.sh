#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work" tests/fixtures/RowSetWriterProbe.java
jar cfe "$work/test.jar" RowSetWriterProbe -C "$work" RowSetWriterProbe.class
if (($# == 0)); then set -- 8 11 17 21 25; fi
for version in "$@"; do
    target/debug/javawc-cli run --java-version "$version" "$work/test.jar" | grep -Fx 'PASS RowSetWriterProbe'
done
