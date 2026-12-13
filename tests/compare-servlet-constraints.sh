#!/usr/bin/env bash
# Tomcat is used for javac and the OpenJDK reference process only.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}/org/apache/tomcat/embed/tomcat-embed-core
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for ns in jakarta javax; do
    if [[ $ns == jakarta ]]; then
        api=${JAVAWC_TOMCAT11:-$repo/11.0.27/tomcat-embed-core-11.0.27.jar}
    else
        api=${JAVAWC_TOMCAT9:-$repo/9.0.118/tomcat-embed-core-9.0.118.jar}
    fi
    for probe in ServletConstraintsProbe ServletAnnotationConstraintsProbe; do
        sed "s/^import jakarta\./import $ns./" "tests/fixtures/$probe.java" >"$work/$probe.java"
        classes="$work/$ns/$probe"
        javac --release 17 -cp "$api" -d "$classes" "$work/$probe.java"
        jar cfe "$work/app.jar" "$probe" -C "$classes" .
        java -Duser.language=en -cp "$work/app.jar:$api" "$probe" >"$work/reference"
        "$cli" run "$work/app.jar" >"$work/actual"
        diff -u "$work/reference" "$work/actual"
        echo "PASS $probe ($ns)"
    done
done
