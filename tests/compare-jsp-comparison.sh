#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tomcat="${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}/org/apache/tomcat/embed"
version=11.0.27
core="$tomcat/tomcat-embed-core/$version/tomcat-embed-core-$version.jar"
el="$tomcat/tomcat-embed-el/$version/tomcat-embed-el-$version.jar"
web="$work/app/WEB-INF"
mkdir -p "$web/classes"
echo '<web-app version="6.1"/>' >"$web/web.xml"
javac --release 17 -cp "$core" -d "$web/classes" tests/fixtures/ServletComparisonProbe.java
cat >"$work/Reference.java" <<'JAVA'
import jakarta.el.*;
public class Reference {
    public static void main(String[] expressions) {
        ELProcessor el = new ELProcessor();
        ServletComparisonProbe.values(el::defineBean);
        for (String expression : expressions) {
            try {
                System.out.println((Object) el.eval(expression));
            } catch (ELException expected) {
                System.out.println("error");
            }
        }
    }
}
JAVA
expressions=("first eq 'ZETA'" "'ZETA' eq first" "first ne second" "first eq ''"
             "first eq 'ALPHA'" "first lt second" "second ge first"
             "low lt high" "low eq high" "low eq 'same'" "'same' eq high"
             "top gt low" "top ge low" "plain lt top" "plain ge top"
             "first eq 'display'" "low lt first")
java -cp "$web/classes:$core:$el" "$work/Reference.java" "${expressions[@]}" >"$work/expected"
# EL 6.0 sections 1.9.1 and 1.25.2 require lexical comparison
# using Enum.name(). Tomcat 11.0.27 tries to resolve ZZZ as an enum.
expressions+=("first lt 'ZZZ'" "'ZZZ' gt first" "first" "first += '-end'")
printf 'true\ntrue\nZETA\nZETA-end\n' >>"$work/expected"
{
    printf '%s' '<%@ page contentType="text/plain" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>'
    for expr in "${expressions[@]}"; do
        printf '<c:catch var="failure">${%s}</c:catch><c:if test="${not empty failure}">error</c:if>\n' "$expr"
    done
} >"$web/check.jsp"
jar cf "$work/app.war" -C "$work/app" .
cli=target/debug/javawc-cli
"$cli" wasm "$work/app.war" -o "$work/app.wasm"
python3 tests/fixtures/serve_injection.py "$cli" "$work/app.wasm" /compare >"$work/actual"
diff -u "$work/expected" "$work/actual"
