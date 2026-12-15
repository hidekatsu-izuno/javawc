#!/usr/bin/env bash
# Compare portable CDI custom passivating scope validation against Weld SE.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
weld=${JAVAWC_WELD:-$repo/org/jboss/weld/se/weld-se-shaded/6.0.3.Final/weld-se-shaded-6.0.3.Final.jar}
tomcat="$repo/org/apache/tomcat/embed/tomcat-embed-core/11.0.27/tomcat-embed-core-11.0.27.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
classes="$work/app/WEB-INF/classes"
services="$classes/META-INF/services"
mkdir -p "$services"
cat >"$services/jakarta.enterprise.inject.spi.Extension" <<'SERVICE'
probe.ServletCdiExtensionPassivationProbe$Registration
SERVICE
cat >"$work/Reference.java" <<'JAVA'
import org.jboss.weld.environment.se.Weld;
import probe.ServletCdiExtensionPassivationProbe;

class Reference {
    public static void main(String[] args) {
        try (var context = new Weld().initialize()) {
            var app = context.select(ServletCdiExtensionPassivationProbe.class).get();
            System.out.println(app.result());
            System.out.println(app.result());
        }
    }
}
JAVA
javac --release 17 -cp "$tomcat:$weld" -d "$classes" tests/fixtures/ServletCdiExtensionPassivationProbe.java
javac --release 17 -cp "$classes:$tomcat:$weld" -d "$work/ref" "$work/Reference.java"
printf '%s\n' '<beans xmlns="https://jakarta.ee/xml/ns/jakartaee" version="4.0" bean-discovery-mode="annotated"/>' >"$classes/META-INF/beans.xml"
java -cp "$work/ref:$classes:$tomcat:$weld" Reference >"$work/reference" 2>"$work/weld.log" || {
    cat "$work/weld.log" >&2
    exit 1
}
diff -u - "$work/reference" <<'EXPECTED'
extension passivation 1
extension passivation 2
EXPECTED
legacy="${JAVAWC_CDI2:-$repo/javax/enterprise/cdi-api/2.0.SP1/cdi-api-2.0.SP1.jar}"
legacy+=":$repo/javax/inject/javax.inject/1/javax.inject-1.jar"
for namespace in jakarta javax; do
    if [[ $namespace == javax ]]; then
        mv "$services/jakarta.enterprise.inject.spi.Extension" "$services/javax.enterprise.inject.spi.Extension"
        sed -e 's/jakarta.enterprise/javax.enterprise/g' -e 's/jakarta.inject/javax.inject/g' \
            tests/fixtures/ServletCdiExtensionPassivationProbe.java >"$work/ServletCdiExtensionPassivationProbe.java"
        javac --release 17 -cp "$tomcat:$legacy" -d "$classes" "$work/ServletCdiExtensionPassivationProbe.java"
    fi
    jar cf "$work/extension-passivation.war" -C "$work/app" .
    "$cli" compile "$work/extension-passivation.war" -o "$work/extension-passivation.wasm" 2>"$work/compiler.log" || {
        cat "$work/compiler.log" >&2
        exit 1
    }
    JAVAWC_STARTUP_TIMEOUT=${JAVAWC_STARTUP_TIMEOUT:-600} JAVAWC_REQUEST_TIMEOUT=${JAVAWC_REQUEST_TIMEOUT:-600} \
    python3 tests/fixtures/serve_injection.py "$cli" "$work/extension-passivation.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $namespace CDI portable extension passivation"
done

mv "$services/javax.enterprise.inject.spi.Extension" "$services/jakarta.enterprise.inject.spi.Extension"
for failure in bean dependency constructor initializer; do
    diagnostic=dependency
    case "$failure" in
        bean) edit='s/class Item implements Serializable/class Item/'; expected=WELD-000072; diagnostic=bean ;;
        dependency) edit='s/transient Temporary/Temporary/'; expected=WELD-001413 ;;
        constructor) edit='s/@TransientReference Temporary constructorArg/Temporary constructorArg/'; expected=WELD-001413 ;;
        initializer) edit='s/@TransientReference Temporary initializerArg/Temporary initializerArg/'; expected=WELD-001413 ;;
    esac
    sed "$edit" tests/fixtures/ServletCdiExtensionPassivationProbe.java >"$work/ServletCdiExtensionPassivationProbe.java"
    javac --release 17 -cp "$tomcat:$weld" -d "$classes" "$work/ServletCdiExtensionPassivationProbe.java"
    if java -cp "$work/ref:$classes:$tomcat:$weld" Reference >"$work/reference" 2>"$work/weld.log"; then
        echo "Weld accepted nonserializable $failure" >&2
        exit 1
    fi
    grep -Fq "$expected" "$work/weld.log" || { cat "$work/weld.log" >&2; exit 1; }
    jar cf "$work/invalid.war" -C "$work/app" .
    if "$cli" compile "$work/invalid.war" -o "$work/invalid.wasm" 2>"$work/compiler.log"; then
        echo "javawc accepted nonserializable $failure" >&2
        exit 1
    fi
    grep -Fq "passivating $diagnostic" "$work/compiler.log" || { cat "$work/compiler.log" >&2; exit 1; }
    echo "PASS CDI rejected nonserializable $failure"
done
