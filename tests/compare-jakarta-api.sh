#!/usr/bin/env bash
# Only the declaration inventory uses these API jars.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}/jakarta
options=()
extra=()
if [[ ${1:-} == --packages ]]; then
    shift
    options+=(-Djavawc.byPackage=true)
    source tests/jakarta-extension-jars.sh
    extra+=("${CDI_API_JAR:-$(jakarta_api enterprise/jakarta.enterprise.cdi-api/4.1.0/jakarta.enterprise.cdi-api-4.1.0.jar)}")
    extra+=("${CDI_MODEL_JAR:-$(jakarta_api enterprise/jakarta.enterprise.lang-model/4.1.0/jakarta.enterprise.lang-model-4.1.0.jar)}")
    extra+=("$(jakarta_api validation/jakarta.validation-api/3.1.1/jakarta.validation-api-3.1.1.jar)")
    extra+=("$(jakarta_api servlet/jsp/jstl/jakarta.servlet.jsp.jstl-api/3.0.2/jakarta.servlet.jsp.jstl-api-3.0.2.jar)")
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
classes=${JAVAWC_API_CLASSES:-$work/classes}
if [[ -z ${JAVAWC_API_CLASSES:-} ]]; then
    JAVAWC_API_OUTPUT="$work/classes" cargo test --locked --lib export_jakarta_declarations -- --ignored >&2
fi
java "${options[@]}" tests/JakartaDeclarations.java "$classes" "${1:-$work/missing.tsv}" \
    "$repo/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar" \
    "$repo/annotation/jakarta.annotation-api/3.0.0/jakarta.annotation-api-3.0.0.jar" \
    "$repo/inject/jakarta.inject-api/2.0.1/jakarta.inject-api-2.0.1.jar" \
    "$repo/json/jakarta.json-api/2.1.3/jakarta.json-api-2.1.3.jar" "${extra[@]}"
