#!/usr/bin/env bash
# A shadowed API class must not contribute annotations to web deployment.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
api=${JAVAWC_SERVLET_API:-$HOME/.m2/repository/jakarta/servlet/jakarta.servlet-api/5.0.0/jakarta.servlet-api-5.0.0.jar}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
web="$work/web/WEB-INF"
mkdir -p "$web/classes" "$web/lib"
cat >"$work/Endpoint.java" <<'JAVA'
@jakarta.servlet.annotation.WebServlet("/probe")
public class Endpoint extends jakarta.servlet.http.HttpServlet {}
JAVA
cat >"$work/Cookie.java" <<'JAVA'
package jakarta.servlet.http;
@jakarta.servlet.annotation.WebServlet
public class Cookie {}
JAVA
cat >"$work/ContextKey.java" <<'JAVA'
package io.opentelemetry.context;
@jakarta.servlet.annotation.WebServlet
public interface ContextKey<T> {}
JAVA
javac --release 8 -Xlint:-options -cp "$api" -d "$web/classes" "$work/Endpoint.java"
javac --release 8 -Xlint:-options -cp "$api" -d "$work/bundled" "$work/Cookie.java" "$work/ContextKey.java"
jar cf "$web/lib/provider.jar" -C "$work/bundled" io
cp -R "$work/bundled/jakarta" "$web/classes/"
jar cf "$work/web.war" -C "$work/web" .
"$cli" compile --java-version 25 --enable-opentelemetry "$work/web.war" -o "$work/web.wasm"
if "$cli" compile --java-version 25 "$work/web.war" -o "$work/bad.wasm" 2>"$work/err"; then
    echo "missing application annotation error" >&2
    exit 1
fi
grep -Fq 'ContextKey.class' "$work/err"
grep -Fq '@WebServlet needs a URL pattern' "$work/err"
echo 'PASS runtime priority in Servlet annotation discovery'
