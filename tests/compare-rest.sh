#!/usr/bin/env bash
# Only the OpenJDK reference server loads Jersey. The WAR contains application classes.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
mvn -q -B -f tests/rest/pom.xml org.apache.maven.plugins:maven-dependency-plugin:3.8.1:build-classpath -Dmdep.outputFile="$work/classpath"
cp=$(cat "$work/classpath")
classes="$work/app/WEB-INF/classes"
mkdir -p "$classes"
javac --release 17 -cp "$cp" -d "$classes" tests/rest/{Api,BookBase,Books}.java
jar cf "$work/app.war" -C "$work/app" .
javac --release 17 -cp "$cp:$classes" -d "$work" tests/rest/Reference.java
"$cli" compile --java-version 25 "$work/app.war" -o "$work/app.wasm"
mkdir -p "$work/legacy/WEB-INF/classes"
for source in Api BookBase Books; do
    sed 's/^import jakarta[.]/import javax./' "tests/rest/$source.java" >"$work/$source.java"
done
javac --release 17 -cp "$cp" -d "$work/legacy/WEB-INF/classes" "$work"/{Api,BookBase,Books}.java
jar cf "$work/legacy.war" -C "$work/legacy" .
"$cli" compile --java-version 25 "$work/legacy.war" -o "$work/legacy.wasm"
"$cli" compile --java-version 25 --wasi-http-component "$work/app.war" -o "$work/app.component.wasm"
python3 tests/rest/compare.py "$work:$cp:$classes" "$cli" "$work/app.wasm" "$work/legacy.wasm" "$work/app.component.wasm"
check_rejected() {
    local extra=$1 reason=$2
    local dir="$work/$extra/WEB-INF/classes"
    mkdir -p "$dir"
    javac --release 17 -cp "$cp:$classes" -d "$dir" "tests/rest/$extra.java"
    jar cf "$work/$extra.war" -C "$work/app" . -C "$work/$extra" "WEB-INF/classes/example/$extra.class"
    if "$cli" compile "$work/$extra.war" -o "$work/$extra.wasm" >"$work/log" 2>&1; then
        echo "WAR with $extra unexpectedly compiled" >&2
        exit 1
    fi
    grep -F "$reason" "$work/log" || { cat "$work/log" >&2; exit 1; }
}
# Until providers are linked, a request filter must never be silently bypassed.
check_rejected Guard "REST providers require runtime integration: example.Guard"
check_rejected InvalidEntity "multiple REST entity parameters on /api/invalid"
check_rejected Ambiguous "ambiguous REST mapping doPost /api/ambiguous"
check_rejected InvalidRegex "invalid REST expression on /api/invalid-regex/"
check_rejected InvalidParameter "unsupported REST parameter type Lexample/InvalidParameter; on /api/invalid-parameter"
check_rejected InvalidForm "REST form and entity parameters cannot share the body on /api/invalid-form"
check_rejected RecursiveBean "recursive REST bean example/RecursiveBean on /api/recursive"
check_rejected BeanEntity "REST form and entity parameters cannot share the body on /api/bean-entity"
check_rejected InvalidConstructor "no injectable public REST constructor for example/InvalidConstructor"
