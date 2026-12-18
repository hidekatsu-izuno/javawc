#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work" tests/fixtures/ZipUriRoundTripProbe.java
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
cd "$work"
printf data > one
jar cfM plain.zip one
for archive in 'sample files.zip' 'literal%20.zip' 'hash#name.zip'; do
    cp plain.zip "$archive"
done
for java in "$@"; do
    "$java" -version
    "$java" -cp . ZipUriRoundTripProbe
done
