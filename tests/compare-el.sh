#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
api=${JAVAWC_EL_API:-$HOME/.m2/repository/org/apache/tomcat/embed/tomcat-embed-el/11.0.27/tomcat-embed-el-11.0.27.jar}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probes=(ElManagerProbe ElProcessorProbe ElFactoryProbe ElMetadataProbe ElContextProbe ElResolverProbe ElIndexProbe ElLambdaProbe ElConverterProbe ElBeanNameProbe ElImportProbe ElOptionalProbe ElCoercionProbe ElArrayCoercionProbe ElNumericProbe ElBeanResolverProbe ElBeanPropertyProbe ElCustomBeanProbe ElBeanInvokeProbe ElStaticFieldProbe ElStaticInvokeProbe ElRecordProbe)
if (( $# )); then probes=("$@"); fi
for probe in "${probes[@]}"; do
    sources=("tests/fixtures/$probe.java")
    classpath=$api
    if [[ $probe == JspElResolverProbe ]]; then
        repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
        jsp=${JAVAWC_JSP4_API:-$repo/jakarta/servlet/jsp/jakarta.servlet.jsp-api/4.0.0/jakarta.servlet.jsp-api-4.0.0.jar}
        servlet=$repo/jakarta/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar
        classpath="$jsp:$servlet:$api"
    fi
    if [[ $probe == ElImportProbe ]]; then
        sources+=(tests/fixtures/elimports/Deferred.java)
    fi
    javac --release 17 -cp "$classpath" -d "$work/$probe" "${sources[@]}"
    jar cfe "$work/probe.jar" "$probe" -C "$work/$probe" .
    "${JAVAWC_REFERENCE_JAVA:-java}" -cp "$classpath:$work/$probe" "$probe" >"$work/expected"
    "$cli" compile --java-version 17 "$work/probe.jar" -o "$work/probe.wasm"
    if [[ ${JAVAWC_REPORT_SIZE:-0} == 1 ]]; then echo "$probe Wasm $(wc -c <"$work/probe.wasm") bytes"; fi
    "$cli" run "$work/probe.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe"
done
