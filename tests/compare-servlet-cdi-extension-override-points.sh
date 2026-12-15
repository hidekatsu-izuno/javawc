#!/usr/bin/env bash
# Compare portable extension injection point overrides against Weld SE.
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
probe.ServletCdiExtensionOverridePointsProbe$Registered
SERVICE
cat >"$work/Reference.java" <<'JAVA'
import org.jboss.weld.environment.se.Weld;
import probe.ServletCdiExtensionOverridePointsProbe;

class Reference {
    public static void main(String[] args) {
        try (var context = new Weld().initialize()) {
            var app = context.select(ServletCdiExtensionOverridePointsProbe.class).get();
            System.out.println(app.result());
            System.out.println(app.result());
        }
    }
}
JAVA
javac --release 17 -cp "$tomcat:$weld" -d "$classes" tests/fixtures/ServletCdiExtensionOverridePointsProbe.java
javac --release 17 -cp "$classes:$tomcat:$weld" -d "$work/ref" "$work/Reference.java"
printf '%s\n' '<beans xmlns="https://jakarta.ee/xml/ns/jakartaee" version="4.0" bean-discovery-mode="annotated"/>' >"$classes/META-INF/beans.xml"
java -cp "$work/ref:$classes:$tomcat:$weld" Reference >"$work/reference" 2>"$work/weld.log" || {
    cat "$work/weld.log" >&2
    exit 1
}
diff -u - "$work/reference" <<'EXPECTED'
extension override points 1
extension override points 2
EXPECTED
legacy="${JAVAWC_CDI2:-$repo/javax/enterprise/cdi-api/2.0.SP1/cdi-api-2.0.SP1.jar}"
legacy+=":$repo/javax/inject/javax.inject/1/javax.inject-1.jar"
for namespace in jakarta javax; do
    if [[ $namespace == javax ]]; then
        mv "$services/jakarta.enterprise.inject.spi.Extension" "$services/javax.enterprise.inject.spi.Extension"
        # Instance.Handle was added after CDI 2.0.
        sed -e '/CDI 4 handles/,/throw new AssertionError("handle points");/d' -e 's/jakarta.enterprise/javax.enterprise/g' -e 's/jakarta.inject/javax.inject/g' \
            tests/fixtures/ServletCdiExtensionOverridePointsProbe.java >"$work/ServletCdiExtensionOverridePointsProbe.java"
        javac --release 17 -cp "$tomcat:$legacy" -d "$classes" "$work/ServletCdiExtensionOverridePointsProbe.java"
    fi
    jar cf "$work/extension-override-points.war" -C "$work/app" .
    "$cli" compile "$work/extension-override-points.war" -o "$work/extension-override-points.wasm" 2>"$work/compiler.log" || {
        cat "$work/compiler.log" >&2
        exit 1
    }
    JAVAWC_STARTUP_TIMEOUT=${JAVAWC_STARTUP_TIMEOUT:-600} JAVAWC_REQUEST_TIMEOUT=${JAVAWC_REQUEST_TIMEOUT:-600} \
    python3 tests/fixtures/serve_injection.py "$cli" "$work/extension-override-points.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $namespace CDI portable extension override points"
done
