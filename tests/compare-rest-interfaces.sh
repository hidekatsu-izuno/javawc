#!/usr/bin/env bash
# The reference API JAR is deliberately absent from the deployment.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
api=${JAVAWC_REST_API:-$repo/jakarta/ws/rs/jakarta.ws.rs-api/4.0.0/jakarta.ws.rs-api-4.0.0.jar}
legacy=${JAVAWC_REST_LEGACY_API:-$repo/javax/ws/rs/javax.ws.rs-api/2.1.1/javax.ws.rs-api-2.1.1.jar}
# Only the OpenJDK reference process needs an implementation of RuntimeDelegate.
provider=${JAVAWC_REST_REFERENCE_PROVIDER:-$repo/org/glassfish/jersey/core/jersey-common/4.0.0/jersey-common-4.0.0.jar:$repo/jakarta/inject/jakarta.inject-api/2.0.1/jakarta.inject-api-2.0.1.jar}
if (( $# == 0 )); then set -- RestCacheProbe RestCookieProbe RestUriProbe RestLinkProbe RestShutdownProbe RestMapProbe RestEntityProbe RestMediaProbe RestResponseProbe RestExceptionsProbe RestGenericProbe RestBuilderProbe RestContractProbe RestCoreProbe RestExtProbe RestClientProbe RestDelegateProbe; fi
failed=0
for probe in "$@"; do
    for namespace in jakarta javax; do
        classpath=$api
        if [[ $namespace == javax ]]; then
            case "$probe" in RestContractProbe|RestMapProbe|RestGenericProbe|RestBuilderProbe|RestEntityProbe|RestExceptionsProbe) ;; *) continue ;; esac
            classpath=$legacy
        fi
        out=$work/$namespace-$probe
        sed "s/^import jakarta\.ws\.rs\./import $namespace.ws.rs./" "tests/fixtures/$probe.java" > "$work/$probe.java"
        javac --release 17 -cp "$classpath" -d "$out" "$work/$probe.java"
        jar cfe "$out.jar" "$probe" -C "$out" .
        case "$probe" in
            RestCacheProbe|RestCookieProbe|RestUriProbe|RestLinkProbe|RestMediaProbe|RestResponseProbe|RestExceptionsProbe)
                # The legacy archive runs through javawc's javax aliases. Its
                # reference is the same program using the Jakarta 4 provider.
                if [[ $namespace == javax ]]; then
                    cp "$work/jakarta-$probe.expected" "$out.expected"
                else
                    java -cp "$out.jar:$classpath:$provider" "$probe" > "$out.expected"
                fi ;;
            *) java -cp "$out.jar:$classpath" "$probe" > "$out.expected" ;;
        esac
        args=()
        if [[ $probe == RestResponseProbe ]]; then args=(-- check-status-range); fi
        if [[ $probe == RestLinkProbe ]]; then args=(-- check-quoted-semicolon); fi
        if target/debug/javawc-cli run --java-version 25 "$out.jar" "${args[@]}" > "$out.actual" &&
           diff -u "$out.expected" "$out.actual"; then
            echo "PASS $probe ($namespace)"
        else
            echo "FAIL $probe ($namespace)" >&2
            failed=1
        fi
    done
done
exit "$failed"
