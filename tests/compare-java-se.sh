#!/usr/bin/env bash
# Compare the Java 25 platform declaration surface without running the full suite.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
classes=${UNJW_API_CLASSES:-$work/classes}
if [[ -z ${UNJW_API_CLASSES:-} ]]; then
    UNJW_API_OUTPUT="$work/classes" cargo test --locked --lib export_java_se_declarations -- --ignored >&2
fi
"${UNJW_REFERENCE_JAVA:-java}" tests/JavaSeDeclarations.java "$classes" "$@"
