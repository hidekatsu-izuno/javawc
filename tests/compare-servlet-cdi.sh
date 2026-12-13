#!/usr/bin/env bash
# The reference process uses Weld. The WAR has no container or CDI API jars.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
weld=${JAVAWC_WELD:-$repo/org/jboss/weld/se/weld-se-shaded/6.0.3.Final/weld-se-shaded-6.0.3.Final.jar}
tomcat="$repo/org/apache/tomcat/embed/tomcat-embed-core/11.0.27/tomcat-embed-core-11.0.27.jar"
legacy="${JAVAWC_TOMCAT9:-$repo/org/apache/tomcat/embed/tomcat-embed-core/9.0.118/tomcat-embed-core-9.0.118.jar}"
legacy+=":${JAVAWC_CDI2:-$repo/javax/enterprise/cdi-api/2.0.SP1/cdi-api-2.0.SP1.jar}"
legacy+=":$repo/javax/inject/javax.inject/1/javax.inject-1.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/Reference.java" <<'JAVA'
import org.jboss.weld.environment.se.Weld;
import probe.ServletCdiProbe;
class Reference {
    public static void main(String[] args) {
        Weld weld = new Weld().disableDiscovery().addBeanClasses(ServletCdiProbe.class,
                ServletCdiProbe.Plain.class, ServletCdiProbe.East.class, ServletCdiProbe.West.class,
                ServletCdiProbe.Hidden.class, excluded.Hidden.class);
        try (var context = weld.initialize()) {
            ServletCdiProbe app = context.select(ServletCdiProbe.class).get();
            for (int i = 0; i < 2; i++) System.out.println(app.result());
        }
    }
}
JAVA
cat >"$work/Hidden.java" <<'JAVA'
package excluded;
public class Hidden implements probe.ServletCdiProbe.Service {
    public String id() { return "vetoed package"; }
}
JAVA
for namespace in jakarta javax; do
    classes="$work/$namespace/WEB-INF/classes"
    echo "@$namespace.enterprise.inject.Vetoed package excluded;" >"$work/package-info.java"
    sed "s/^import jakarta\./import $namespace./" tests/fixtures/ServletCdiProbe.java >"$work/ServletCdiProbe.java"
    cp="$tomcat:$weld"
    if [[ $namespace == javax ]]; then cp=$legacy; fi
    javac --release 17 -cp "$cp" -d "$classes" "$work/ServletCdiProbe.java" "$work/Hidden.java" "$work/package-info.java"
    if [[ $namespace == jakarta ]]; then
        javac -cp "$classes:$cp" -d "$work/ref" "$work/Reference.java"
        java -cp "$work/ref:$classes:$cp" Reference >"$work/expected"
    fi
    jar cf "$work/app.war" -C "$work/$namespace" .
    "$cli" compile "$work/app.war" -o "$work/app.wasm"
    "$cli" compile --wasi-http-component "$work/app.war" -o "$work/app.component.wasm"
    for artifact in app.wasm app.component.wasm; do
        python3 tests/fixtures/serve_injection.py "$cli" "$work/$artifact" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS ServletCdiProbe ($namespace, $artifact)"
    done
done
