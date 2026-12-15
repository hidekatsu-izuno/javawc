#!/usr/bin/env bash
# Compare portable extension injection target replacement against Weld SE.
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
# Portable CDI extension
probe.ServletCdiExtensionTargetReplacementProbe$Registered
SERVICE
cat >"$work/Reference.java" <<'JAVA'
import org.jboss.weld.environment.se.Weld;
import probe.ServletCdiExtensionTargetReplacementProbe;

class Reference {
    public static void main(String[] args) {
        try (var context = new Weld().initialize()) {
            var app = context.select(ServletCdiExtensionTargetReplacementProbe.class).get();
            System.out.println(app.result());
            System.out.println(app.result());
        }
    }
}
JAVA
javac --release 17 -cp "$tomcat:$weld" -d "$classes" tests/fixtures/ServletCdiExtensionTargetReplacementProbe.java
javac --release 17 -cp "$classes:$tomcat:$weld" -d "$work/ref" "$work/Reference.java"
printf '%s\n' '<beans xmlns="https://jakarta.ee/xml/ns/jakartaee" version="4.0" bean-discovery-mode="annotated"/>' >"$classes/META-INF/beans.xml"
java -cp "$work/ref:$classes:$tomcat:$weld" Reference >"$work/reference" 2>"$work/weld.log" || {
    cat "$work/weld.log" >&2
    exit 1
}
diff -u - "$work/reference" <<'EXPECTED'
extension target replacement 1
extension target replacement 2
EXPECTED
legacy="${JAVAWC_CDI2:-$repo/javax/enterprise/cdi-api/2.0.SP1/cdi-api-2.0.SP1.jar}"
legacy+=":$repo/javax/inject/javax.inject/1/javax.inject-1.jar"
legacy+=":$repo/javax/annotation/javax.annotation-api/1.2/javax.annotation-api-1.2.jar"
for namespace in jakarta javax; do
    if [[ $namespace == javax ]]; then
        mv "$services/jakarta.enterprise.inject.spi.Extension" "$services/javax.enterprise.inject.spi.Extension"
        sed -e 's/jakarta.annotation/javax.annotation/g' -e 's/jakarta.enterprise/javax.enterprise/g' -e 's/jakarta.inject/javax.inject/g' \
            tests/fixtures/ServletCdiExtensionTargetReplacementProbe.java >"$work/ServletCdiExtensionTargetReplacementProbe.java"
        javac --release 17 -cp "$tomcat:$legacy" -d "$classes" "$work/ServletCdiExtensionTargetReplacementProbe.java"
    fi
    jar cf "$work/extension-target-replacement.war" -C "$work/app" .
    "$cli" compile "$work/extension-target-replacement.war" -o "$work/extension-target-replacement.wasm" 2>"$work/compiler.log" || {
        cat "$work/compiler.log" >&2
        exit 1
    }
    JAVAWC_STARTUP_TIMEOUT=${JAVAWC_STARTUP_TIMEOUT:-600} JAVAWC_REQUEST_TIMEOUT=${JAVAWC_REQUEST_TIMEOUT:-600} \
    python3 tests/fixtures/serve_injection.py "$cli" "$work/extension-target-replacement.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $namespace CDI portable extension target replacement"
done
