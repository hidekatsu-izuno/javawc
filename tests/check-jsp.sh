#!/usr/bin/env bash
# Build-time translation and diagnostics, with no Java or Servlet container.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/app/WEB-INF"
package() {
    python3 - "$work" <<'PY'
import pathlib, sys, zipfile
work = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(work / "app.war", "w") as out:
    for path in sorted((work / "app").rglob("*")):
        if path.is_file():
            out.write(path, path.relative_to(work / "app"))
PY
}
reject() {
    package
    if "$cli" compile "$work/app.war" -o "$work/app.wasm" >"$work/log" 2>&1; then
        echo "Unexpected success for $1" >&2
        exit 1
    fi
    grep -Fq "$1" "$work/log" || { cat "$work/log" >&2; exit 1; }
}
echo '<web-app version="6.1"/>' >"$work/app/WEB-INF/web.xml"
cat >"$work/app/index.jsp" <<'JSP'
<%@ page pageEncoding="UTF-8" session="false" %>
<%@ include file="WEB-INF/part.jspf" %>
JSP
reject '/index.jsp:2: missing JSP resource /WEB-INF/part.jspf'
echo '<%@ include file="../index.jsp" %>' >"$work/app/WEB-INF/part.jspf"
reject '/WEB-INF/part.jspf:1: cyclic JSP include /index.jsp'
printf 'line 1\nline 2\n<%%= 1 %%>\n' >"$work/app/WEB-INF/part.jspf"
reject '/WEB-INF/part.jspf:3: unsupported JSP'
printf 'line 1\nline 2\n${unknown.foo}\n' >"$work/app/WEB-INF/part.jspf"
reject '/WEB-INF/part.jspf:3: unsupported EL'
echo '<%@ include file="../../secret" %>' >"$work/app/WEB-INF/part.jspf"
reject 'include escapes document root'
echo '${pageContext.request.unrecognized}' >"$work/app/WEB-INF/part.jspf"
reject '/WEB-INF/part.jspf:1: unsupported EL'
echo '${empty requestScope.items}' >"$work/app/WEB-INF/part.jspf"
reject '/WEB-INF/part.jspf:1: unsupported EL empty operand'
echo '${not empty applicationScope.items}' >"$work/app/WEB-INF/part.jspf"
reject '/WEB-INF/part.jspf:1: unsupported EL empty operand'
cat >"$work/app/WEB-INF/part.jspf" <<'JSP'
${"bad\q"}
JSP
reject '/WEB-INF/part.jspf:1: invalid EL escape'
cat >"$work/app/WEB-INF/part.jspf" <<'JSP'
${param['a' + 'b']}
JSP
reject '/WEB-INF/part.jspf:1: unsupported EL string'
cat >"$work/app/WEB-INF/part.jspf" <<'JSP'
${"unterminated}
JSP
reject '/WEB-INF/part.jspf:1: unclosed EL expression'
echo '${empty param.name}:${empty initParam.name}:${true}:${null}:${-123}' >"$work/app/WEB-INF/part.jspf"
package
"$cli" compile "$work/app.war" -o "$work/app.wasm"
echo 'value=${param.x} ${empty param.x} ${not empty param.name} ${!empty header.test} ${empty null} ${true} ${null} ${-123} ${applicationScope.title} ${initParam.name} ${pageContext.request.method}'  >"$work/app/WEB-INF/part.jspf"
cat >>"$work/app/WEB-INF/part.jspf" <<'JSP'
${'a}b'}:${'can\'t'}:${"a\"b"}:${'a\\b'}:${empty 'a}b'}:${param['q}x']}
JSP
package
for version in 8 11 17 21 25; do
    "$cli" compile --java-version "$version" "$work/app.war" -o "$work/app.wasm"
done
echo 'PASS JSP translation and diagnostics'
