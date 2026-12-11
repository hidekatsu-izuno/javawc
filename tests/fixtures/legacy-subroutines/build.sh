#!/usr/bin/env bash
set -euo pipefail

fixture=$(cd -- "$(dirname -- "$0")" && pwd)
output=$1
version=${2:-49}
mode=${3:-archive}
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT

python3 "$fixture/generate.py" "$temp/LegacyFinally.class" "$version"
if [[ "$mode" == loader ]]; then
    javac --release 8 -Xlint:-options -d "$temp" "$fixture/LegacySubroutineLoaderProbe.java"
    mv -- "$temp/LegacyFinally.class" "$temp/LegacyFinally.bin"
    jar cfe "$output" LegacySubroutineLoaderProbe -C "$temp" LegacyFinally.bin -C "$temp" LegacySubroutineLoaderProbe.class
    exit
fi
javac --release 8 -Xlint:-options -classpath "$temp" -d "$temp" "$fixture/LegacySubroutineProbe.java"
jar cfe "$output" LegacySubroutineProbe -C "$temp" LegacyFinally.class -C "$temp" LegacySubroutineProbe.class
