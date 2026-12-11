#!/usr/bin/env bash
set -euo pipefail

fixture=$(cd -- "$(dirname -- "$0")" && pwd)
output=$1
release=${2:-8}
variant=${3:-dynamic}
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT

if [[ "$variant" == loader ]]; then
    javac --release "$release" -d "$temp/classes" "$fixture/LoaderVerificationProbe.java"
    javac --release "$release" -d "$temp/replacement" "$fixture/replacement/VerificationSource.java"
    mkdir -- "$temp/archive"
    cp -- "$temp/classes/LoaderVerificationProbe.class" "$temp/archive/"
    for name in VerificationConsumer VerificationTarget VerificationSource; do
        cp -- "$temp/classes/$name.class" "$temp/archive/$name.bin"
    done
    cp -- "$temp/replacement/VerificationSource.class" "$temp/archive/UnrelatedSource.bin"
    jar cfe "$output" LoaderVerificationProbe -C "$temp/archive" .
    exit
fi

javac --release "$release" -d "$temp/classes" \
    "$fixture/FrameVerificationProbe.java" "$fixture/FrameVerificationCases.java" \
    "$fixture/ArchiveVerificationProbe.java"
mkdir -- "$temp/archive"
python3 - "$temp" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
original = (root / "classes" / "FrameVerificationCases.class").read_bytes()
directory = root / "archive"
(directory / "valid.bin").write_bytes(original)

def mutate(name, pattern, replacement):
    matches = list(re.finditer(pattern, original, re.DOTALL))
    assert len(matches) == 1, (name, len(matches))
    start, end = matches[0].span()
    assert len(replacement) == end - start, name
    (directory / (name + ".bin")).write_bytes(original[:start] + replacement + original[end:])

mutate("return", re.escape(b"\x10\x2a\xac"), b"\x01\x00\xac")
mutate("branch", b"\x10\x13\xac", b"\x01\x00\xac")
mutate("array", re.escape(b"\x2a\xc0") + b"..\xbe\xac", b"\x2a\x00\x00\x00\xbe\xac")
mutate("reference", re.escape(b"\x2a\xc0") + b"..\xb0", b"\x2a\x00\x00\x00\xb0")
mutate("reference-array", re.escape(b"\x2a\xc0") + b".." + re.escape(b"\x4c\x2b\xb0"),
       b"\x2a\x00\x00\x00\x4c\x2b\xb0")
mutate("interface", re.escape(b"\x2b\xc0") + b".." + re.escape(b"\x4d\x2c\xb0"),
       b"\x2b\x00\x00\x00\x4d\x2c\xb0")
mutate("constructor", re.escape(b"\x2a\xb7") + b"..\xb1", b"\x00\x00\x00\x00\xb1")
PY
if [[ "$variant" == dynamic ]]; then
    cp -- "$temp/classes/FrameVerificationProbe.class" "$temp/archive/"
    jar cfe "$output" FrameVerificationProbe -C "$temp/archive" .
else
    cp -- "$temp/archive/$variant.bin" "$temp/classes/FrameVerificationCases.class"
    jar cfe "$output" ArchiveVerificationProbe -C "$temp/classes" ArchiveVerificationProbe.class \
        -C "$temp/classes" FrameVerificationCases.class
fi
