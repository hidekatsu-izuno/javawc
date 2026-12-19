#!/usr/bin/env bash
# The reference API JAR is deliberately absent from the deployment.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
api=${JAVAWC_REST_API:-$repo/jakarta/ws/rs/jakarta.ws.rs-api/4.0.0/jakarta.ws.rs-api-4.0.0.jar}
legacy=${JAVAWC_REST_LEGACY_API:-$repo/javax/ws/rs/javax.ws.rs-api/2.1.1/javax.ws.rs-api-2.1.1.jar}
if (( $# == 0 )); then set -- RestContractProbe RestCoreProbe RestExtProbe RestClientProbe RestDelegateProbe; fi
failed=0
for probe in "$@"; do
    for namespace in jakarta javax; do
        classpath=$api
        if [[ $namespace == javax ]]; then
            [[ $probe == RestContractProbe ]] || continue
            classpath=$legacy
        fi
        out=$work/$namespace-$probe
        sed "s/^import jakarta\.ws\.rs\./import $namespace.ws.rs./" "tests/fixtures/$probe.java" > "$work/$probe.java"
        javac --release 17 -cp "$classpath" -d "$out" "$work/$probe.java"
        jar cfe "$out.jar" "$probe" -C "$out" .
        java -cp "$out.jar:$classpath" "$probe" > "$out.expected"
        if target/debug/javawc-cli run --java-version 25 "$out.jar" > "$out.actual" &&
           diff -u "$out.expected" "$out.actual"; then
            echo "PASS $probe ($namespace)"
        else
            echo "FAIL $probe ($namespace)" >&2
            failed=1
        fi
    done
done
exit "$failed"
