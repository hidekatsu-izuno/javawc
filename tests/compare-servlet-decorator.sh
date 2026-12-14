#!/usr/bin/env bash
# Compare Weld's enabled decorators with a WAR containing application classes only.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
weld=${JAVAWC_WELD:-$repo/org/jboss/weld/se/weld-se-shaded/6.0.3.Final/weld-se-shaded-6.0.3.Final.jar}
tomcat="$repo/org/apache/tomcat/embed/tomcat-embed-core/11.0.27/tomcat-embed-core-11.0.27.jar"
legacy="${JAVAWC_TOMCAT9:-$repo/org/apache/tomcat/embed/tomcat-embed-core/9.0.118/tomcat-embed-core-9.0.118.jar}"
legacy+=":${JAVAWC_CDI2:-$repo/javax/enterprise/cdi-api/2.0.SP1/cdi-api-2.0.SP1.jar}"
legacy+=":$repo/javax/annotation/javax.annotation-api/1.2/javax.annotation-api-1.2.jar"
legacy+=":$repo/javax/inject/javax.inject/1/javax.inject-1.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/Reference.java" <<'JAVA'
import org.jboss.weld.environment.se.Weld;
import probe.ServletDecoratorProbe;
import probe.ServletDecoratorProbe.*;
class Reference {
    public static void main(String[] args) {
        Weld weld = new Weld().disableDiscovery().addBeanClasses(ServletDecoratorProbe.class,
            Plain.class, Shared.class, Label.class, Outer.class, Inner.class, XmlEnabled.class,
            Disabled.class, Special.class, Words.class, Numbers.class, WordDecorator.class)
            .enableDecorators(XmlEnabled.class);
        try (var container = weld.initialize()) {
            var app = container.select(ServletDecoratorProbe.class).get();
            System.out.println(app.result());
            System.out.println(app.result());
        }
    }
}
JAVA
for namespace in jakarta javax; do
    classes="$work/$namespace/WEB-INF/classes"
    cp="$tomcat:$weld"
    if [[ $namespace == javax ]]; then cp=$legacy; fi
    sed "s/^import jakarta\./import $namespace./" tests/fixtures/ServletDecoratorProbe.java >"$work/ServletDecoratorProbe.java"
    javac --release 17 -cp "$cp" -d "$classes" "$work/ServletDecoratorProbe.java"
    if [[ $namespace == jakarta ]]; then
        javac -cp "$classes:$cp" -d "$work/ref" "$work/Reference.java"
        java -cp "$work/ref:$classes:$cp" Reference >"$work/expected"
        grep -Fxq 'true field1(xml(plain1)) field1(xml(plain1)) field1(constructor(xml(shared1))) field2(constructor(xml(shared2))) only(words) numbers' "$work/expected"
    fi
    cat >"$work/$namespace/WEB-INF/beans.xml" <<'XML'
<beans bean-discovery-mode="annotated">
    <decorators><class>probe.ServletDecoratorProbe$XmlEnabled</class></decorators>
</beans>
XML
    jar cf "$work/app.war" -C "$work/$namespace" .
    "$cli" compile "$work/app.war" -o "$work/app.wasm"
    "$cli" compile --wasi-http-component "$work/app.war" -o "$work/app.component.wasm"
    for artifact in app.wasm app.component.wasm; do
        python3 tests/fixtures/serve_injection.py "$cli" "$work/$artifact" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS ServletDecoratorProbe ($namespace, $artifact)"
    done
done

# Missing and multiple delegates are definition errors, not alternative beans.
classes="$work/jakarta/WEB-INF/classes"
for mode in missing multiple; do
    if [[ $mode == missing ]]; then
        sed 's/@Inject @Delegate @Any private Message next;/private Message next;/' \
            tests/fixtures/ServletDecoratorProbe.java >"$work/ServletDecoratorProbe.java"
    else
        sed 's/@Inject @Delegate @Any private Message next;/& @Inject @Delegate Message duplicate;/' \
            tests/fixtures/ServletDecoratorProbe.java >"$work/ServletDecoratorProbe.java"
    fi
    javac --release 17 -cp "$tomcat:$weld" -d "$classes" "$work/ServletDecoratorProbe.java"
    if java -cp "$work/ref:$classes:$tomcat:$weld" Reference >"$work/weld-error" 2>&1; then
        echo "Weld accepted $mode delegates" >&2
        exit 1
    fi
    grep -qi 'delegate' "$work/weld-error"
    jar cf "$work/invalid.war" -C "$work/jakarta" .
    if "$cli" compile "$work/invalid.war" -o "$work/invalid.wasm" >"$work/compiler-error" 2>&1; then
        echo "javawc accepted $mode delegates" >&2
        exit 1
    fi
    grep -Fq 'must declare exactly one @Delegate injection point' "$work/compiler-error"
    echo "PASS ServletDecoratorProbe ($mode delegates)"
done
