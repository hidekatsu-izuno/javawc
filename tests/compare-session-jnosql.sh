#!/usr/bin/env bash
# Conversion gate for the real Eclipse JNoSQL dependency graph. No live database.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${UNJW_CLI:-target/debug/unjw}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
tomcat="$repo/org/apache/tomcat/embed/tomcat-embed-core/11.0.27/tomcat-embed-core-11.0.27.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
src=tests/fixtures/session/jnosql
war="$work/app/WEB-INF"
mkdir -p "$war/classes" "$war/lib"
mvn -q -B -Dmaven.repo.local="$repo" -f "$src/pom.xml" dependency:build-classpath -Dmdep.outputFile="$work/cp"
IFS=: read -r -a jars < <(cat "$work/cp"; echo)
cp "${jars[@]}" "$war/lib/"
javac --release 17 -proc:none -cp "$tomcat" -d "$war/classes" "$src/SessionServlet.java"
jar cf "$work/app.war" -C "$work/app" .
"$cli" wasm --java-version 25 --session-store nosql:example "$work/app.war" -o "$work/app.wasm"
test -s "$work/app.wasm"
echo "PASS Eclipse JNoSQL Redis WAR conversion"
