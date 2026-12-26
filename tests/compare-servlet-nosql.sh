#!/usr/bin/env bash
# Compare two CDI producers against Weld with and without a duplicate API JAR.
set -euo pipefail
cd "$(dirname "$0")/.."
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
cat > "$work/Reference.java" <<'JAVA'
import org.jboss.weld.environment.se.Weld;
import probe.ServletNoSqlProbe;
class Reference {
    public static void main(String[] args) throws Exception {
        try (var context = new Weld().initialize()) {
            System.out.println(context.select(ServletNoSqlProbe.class).get().result());
        }
    }
}
JAVA
javac --release 17 -proc:none -cp "$cp" -d "$classes" tests/fixtures/ServletNoSqlProbe.java
javac --release 17 -proc:none -cp "$classes:$cp" -d "$work/ref" "$work/Reference.java"
echo '<beans xmlns="https://jakarta.ee/xml/ns/jakartaee" version="4.0" bean-discovery-mode="annotated"/>' > "$classes/META-INF/beans.xml"
java -cp "$work/ref:$classes:$cp" Reference > "$work/reference"
grep -Fx 'primary/archive/orders/_id/c17/ttl/FLAT/true' "$work/reference"
for mode in missing ambiguous; do
    if [[ $mode == missing ]]; then
        change='/@Produces Template primary()/d'
        weld_error=WELD-001408
    else
        change='/@Produces Template primary()/a\        @Produces Template duplicate() { return new Store("duplicate"); }'
        weld_error=WELD-001409
    fi
    bad="$work/$mode/WEB-INF/classes"
    mkdir -p "$bad/META-INF"
    cp "$classes/META-INF/beans.xml" "$bad/META-INF/"
    sed "$change" tests/fixtures/ServletNoSqlProbe.java > "$work/ServletNoSqlProbe.java"
    javac --release 17 -proc:none -cp "$cp" -d "$bad" "$work/ServletNoSqlProbe.java"
    if java -cp "$work/ref:$bad:$cp" Reference > "$work/weld.log" 2>&1; then
        echo "Weld accepted $mode Template" >&2
        exit 1
    fi
    grep -Fq "$weld_error" "$work/weld.log" || { cat "$work/weld.log" >&2; exit 1; }
    jar cf "$work/$mode.war" -C "$work/$mode" .
done
for mode in provided bundled; do
    if [[ $mode == bundled ]]; then
        mkdir -p "$work/app/WEB-INF/lib"
        cp "$api" "$work/app/WEB-INF/lib/jakarta.nosql-api.jar"
    fi
    jar cf "$work/app.war" -C "$work/app" .
    "$cli" wasm --java-version 25 "$work/app.war" -o "$work/$mode.wasm"
    python3 tests/fixtures/serve_injection.py "$cli" "$work/$mode.wasm" / > "$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS Jakarta NoSQL CDI ($mode)"
done

for mode in missing ambiguous; do
    diagnostic=$mode
    if [[ $mode == missing ]]; then diagnostic=unsatisfied; fi
    if "$cli" wasm --java-version 25 "$work/$mode.war" -o "$work/$mode.wasm" > "$work/error" 2>&1; then
        echo "unjw accepted $mode Template" >&2
        exit 1
    fi
    grep -Fq "$diagnostic injection for jakarta/nosql/Template" "$work/error" || {
        cat "$work/error" >&2
        exit 1
    }
    echo "PASS Jakarta NoSQL CDI ($mode)"
done
