#!/usr/bin/env bash
# Run through tools/low-load, optionally passing the reference java executables.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work" tests/VerifyRegexUnicode.java
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    "$java" -cp "$work" VerifyRegexUnicode
    JAVAWC_REFERENCE_JAVA="$java" bash tests/compare-runtime.sh --regex-character
done
