#!/usr/bin/env bash
# Compare the installed runtime image with the resolved boot layer on JDK 11+.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -Xlint:-options -d "$work" tests/fixtures/JrtFileSystemProbe.java
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    "$java" -version
    "$java" -cp "$work" JrtFileSystemProbe
    "$java" --limit-modules java.base -cp "$work" JrtFileSystemProbe
done
