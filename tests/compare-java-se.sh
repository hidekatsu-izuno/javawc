#!/usr/bin/env bash
# Compare the Java 25 platform declaration surface without running the full suite.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
classes=${JAVAWC_API_CLASSES:-$work/classes}
if [[ -z ${JAVAWC_API_CLASSES:-} ]]; then
    JAVAWC_API_OUTPUT="$work/classes" cargo test --locked --lib export_java_se_declarations -- --ignored >&2
fi
"${JAVAWC_REFERENCE_JAVA:-java}" tests/JavaSeDeclarations.java "$classes" "$@"
