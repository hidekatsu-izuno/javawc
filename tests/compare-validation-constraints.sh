#!/usr/bin/env bash
# The API JAR is available only to javac and to the reference VM.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
api="${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}/jakarta/validation/jakarta.validation-api/3.1.1/jakarta.validation-api-3.1.1.jar"
probes=(ValidationConstraintProbe ValidationCustomProbe)
if [[ -n ${VALIDATION_PROBE:-} ]]; then probes=("$VALIDATION_PROBE"); fi
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for main in "${probes[@]}"; do
    javac --release 17 -cp "$api" -d "$work/$main" "tests/fixtures/$main.java"
    jar cfe "$work/app.jar" "$main" -C "$work/$main" .
    for java in "$@"; do
        version=$("$java" -XshowSettings:properties -version 2>&1 |
            awk '/java.specification.version =/ {print $3}')
        "$java" -cp "$api:$work/app.jar" "$main" > "$work/expected"
        "${JAVAWC_CLI:-target/debug/javawc-cli}" run --java-version "$version" "$work/app.jar" > "$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $main Java $version"
    done
done
