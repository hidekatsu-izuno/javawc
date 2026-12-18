#!/usr/bin/env bash
# Compare portable extension lifecycle callbacks against Weld SE.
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
probe.ServletCdiExtensionPhasesProbe$Registered
SERVICE
cat >"$work/Reference.java" <<'JAVA'
import org.jboss.weld.environment.se.Weld;
import probe.ServletCdiExtensionPhasesProbe;

class Reference {
    public static void main(String[] args) {
        try (var context = new Weld().initialize()) {
            var app = context.select(ServletCdiExtensionPhasesProbe.class).get();
            System.out.println(app.result());
            System.out.println(app.result());
        }
    }
}
JAVA
javac --release 17 -cp "$tomcat:$weld" -d "$classes" tests/fixtures/ServletCdiExtensionPhasesProbe.java
javac --release 17 -cp "$classes:$tomcat:$weld" -d "$work/ref" "$work/Reference.java"
printf '%s\n' '<beans xmlns="https://jakarta.ee/xml/ns/jakartaee" version="4.0" bean-discovery-mode="annotated"/>' >"$classes/META-INF/beans.xml"
java -cp "$work/ref:$classes:$tomcat:$weld" Reference >"$work/reference" 2>"$work/weld.log" || {
    cat "$work/weld.log" >&2
    exit 1
}
diff -u - "$work/reference" <<'EXPECTED'
extension phases 1
extension phases 2
extension shutdown
EXPECTED
legacy="${JAVAWC_CDI2:-$repo/javax/enterprise/cdi-api/2.0.SP1/cdi-api-2.0.SP1.jar}"
legacy+=":$repo/javax/inject/javax.inject/1/javax.inject-1.jar"
# The local javax.annotation 1.2 Priority cannot target parameters. Keep
# Jakarta Priority from Weld while switching all CDI and injection types.
legacy+=":$weld"
for namespace in jakarta javax; do
    if [[ $namespace == javax ]]; then
        mv "$services/jakarta.enterprise.inject.spi.Extension" "$services/javax.enterprise.inject.spi.Extension"
        sed -e 's/jakarta.enterprise/javax.enterprise/g' -e 's/jakarta.inject/javax.inject/g' \
            tests/fixtures/ServletCdiExtensionPhasesProbe.java >"$work/ServletCdiExtensionPhasesProbe.java"
        javac --release 17 -cp "$tomcat:$legacy" -d "$classes" "$work/ServletCdiExtensionPhasesProbe.java"
    fi
    jar cf "$work/extension-phases.war" -C "$work/app" .
    "$cli" compile "$work/extension-phases.war" -o "$work/extension-phases.wasm" 2>"$work/compiler.log" || {
        cat "$work/compiler.log" >&2
        exit 1
    }
    JAVAWC_STARTUP_TIMEOUT=${JAVAWC_STARTUP_TIMEOUT:-600} JAVAWC_REQUEST_TIMEOUT=${JAVAWC_REQUEST_TIMEOUT:-600} \
    JAVAWC_CAPTURE_LINE="extension shutdown" python3 tests/fixtures/serve_injection.py "$cli" "$work/extension-phases.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $namespace CDI portable extension phases"
done

# A reported problem is deferred until the remaining validation observers run.
cat >"$work/Rejected.java" <<'JAVA'
package probe;
import jakarta.annotation.Priority;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.spi.*;

public class Rejected implements Extension {
    void reject(@Observes @Priority(100) AfterDeploymentValidation event) {
        event.addDeploymentProblem(new IllegalStateException("invalid extension"));
    }
    void later(@Observes @Priority(200) AfterDeploymentValidation event) {
        System.out.println("validation continued");
    }
}
JAVA
javac --release 17 -cp "$tomcat:$weld" -d "$classes" "$work/Rejected.java" tests/fixtures/ServletCdiExtensionPhasesProbe.java
mv "$services/javax.enterprise.inject.spi.Extension" "$services/jakarta.enterprise.inject.spi.Extension"
echo probe.Rejected >"$services/jakarta.enterprise.inject.spi.Extension"
if java -cp "$work/ref:$classes:$tomcat:$weld" Reference >"$work/rejected.out" 2>"$work/rejected.err"; then
    echo "Weld started an invalid deployment" >&2
    exit 1
fi
grep -q 'invalid extension' "$work/rejected.err"
grep -Fxq 'validation continued' "$work/rejected.out"
jar cf "$work/rejected.war" -C "$work/app" .
"$cli" compile "$work/rejected.war" -o "$work/rejected.wasm"
if timeout "${JAVAWC_STARTUP_TIMEOUT:-600}" "$cli" serve --listen 127.0.0.1:0 "$work/rejected.wasm" >"$work/start.log" 2>&1; then
    echo "javawc started an invalid deployment" >&2
    exit 1
fi
grep -Fq 'starting binary Servlet deployment' "$work/start.log" &&
    grep -Fq 'validation continued' "$work/start.log" || {
    cat "$work/start.log" >&2
    exit 1
}
echo "PASS CDI portable extension deployment rejection"
