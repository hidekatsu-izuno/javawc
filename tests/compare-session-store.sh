#!/usr/bin/env bash
# Run the same WAR with and without external session storage.
set -euo pipefail
cd "$(dirname "$0")/.."
backend=file
case "${1:-}" in
    --redis) backend=redis ;;
    "") ;;
    *) echo "usage: $0 [--redis]" >&2; exit 2 ;;
esac
cli=${UNJW_CLI:-target/debug/unjw}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
weld=${UNJW_WELD:-$repo/org/jboss/weld/se/weld-se-shaded/6.0.3.Final/weld-se-shaded-6.0.3.Final.jar}
api=${UNJW_NOSQL_API:-$repo/jakarta/nosql/jakarta.nosql-api/1.0.0/jakarta.nosql-api-1.0.0.jar}
tomcat="$repo/org/apache/tomcat/embed/tomcat-embed-core/11.0.27/tomcat-embed-core-11.0.27.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
classes="$work/app/WEB-INF/classes"
mkdir -p "$classes/META-INF"
cp="$tomcat:$weld:$api"
mkdir -p "$work/data"
javac --release 17 -proc:none -cp "$cp" -d "$classes" tests/fixtures/SessionStoreProbe.java "tests/fixtures/session/$backend/SessionBackend.java"
echo '<beans xmlns="https://jakarta.ee/xml/ns/jakartaee" version="4.0" bean-discovery-mode="annotated"/>' > "$classes/META-INF/beans.xml"
jar cf "$work/app.war" -C "$work/app" .
for arg in nosql: nosql:shop:missing; do
    if "$cli" wasm --java-version 25 --session-store "$arg" "$work/app.war" -o "$work/bad.wasm" > "$work/log" 2>&1; then
        echo "unexpected success for $arg" >&2
        exit 1
    fi
    grep -Eq 'expected --session-store|unsatisfied injection' "$work/log" || { cat "$work/log"; exit 1; }
done
"$cli" wasm --java-version 25 --session-store nosql:shop:fixture "$work/app.war" -o "$work/shop.wasm"
"$cli" wasm --java-version 25 "$work/app.war" -o "$work/plain.wasm"
if "$cli" run --session-store nosql:shop "$work/plain.wasm" > "$work/log" 2>&1; then
    echo "unexpected acceptance of store after conversion" >&2
    exit 1
fi
grep -Fq -- '--session-store requires a WAR input' "$work/log"
python3 tests/fixtures/session_store.py "$cli" "$work" "$backend"
