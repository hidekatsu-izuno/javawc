#!/usr/bin/env bash
# Standalone applications install their own JSP factory before using it.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
api=${JAVAWC_JSP4_API:-$repo/jakarta/servlet/jsp/jakarta.servlet.jsp-api/4.0.0/jakarta.servlet.jsp-api-4.0.0.jar}
servlet=$repo/jakarta/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=JspFactoryProbe
source=tests/fixtures/$probe.java
for namespace in jakarta javax; do
    if [[ $namespace == javax ]]; then
        [[ -n ${JAVAWC_JSP2_API:-} ]] || continue
        api=$JAVAWC_JSP2_API
        servlet=${JAVAWC_SERVLET2_API:-$repo/javax/servlet/servlet-api/2.5/servlet-api-2.5.jar}
        sed 's/^import jakarta\.servlet\./import javax.servlet./' "$source" >"$work/$probe.java"
        source=$work/$probe.java
    fi
    classes=$work/$namespace
    javac --release 17 -cp "$api:$servlet" -d "$classes" "$source"
    jar cfe "$classes.jar" "$probe" -C "$classes" .
    "${JAVAWC_REFERENCE_JAVA:-java}" -cp "$classes:$api:$servlet" "$probe" >"$work/expected"
    "$cli" compile --java-version 17 "$classes.jar" -o "$classes.wasm"
    "$cli" run "$classes.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe ($namespace)"
done
