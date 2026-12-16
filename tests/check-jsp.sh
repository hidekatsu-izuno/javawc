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
# NEC extension 0x8740 exists in windows-31j only. The web label
# resolver treats both encodings as the same charset.
printf '<%%@ page pageEncoding="Shift_JIS" %%>\x87\x40' >"$work/app/index.jsp"
reject '/index.jsp: invalid Shift_JIS input'
printf '<%%@ page pageEncoding="windows-31j" %%>\x87\x40' >"$work/app/index.jsp"
package
"$cli" compile "$work/app.war" -o "$work/app.wasm"
printf '<%%@ page pageEncoding="windows-1252" %%>\x81' >"$work/app/index.jsp"
reject '/index.jsp: invalid windows-1252 input'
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
cat >"$work/app/tag.jsp" <<'JSP'
<%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %>
<c:out value="${param.x}" default="missing"/> ${fn:escapeXml(header.test)}
JSP
echo '<%@ taglib prefix="c" uri="jakarta.tags.core" %><c:out/>' >"$work/app/invalid.jsp"
reject 'missing JSTL action attributes'
echo '<%@ taglib prefix="c" uri="jakarta.tags.core" %><c:out value="x" bad="true"/>' >"$work/app/invalid.jsp"
reject 'unsupported JSTL out attribute'
echo '<%@ taglib prefix="c" uri="jakarta.tags.core" %><c:other value="x"/>' >"$work/app/invalid.jsp"
reject 'unsupported JSTL action c:other'
echo '<%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="c" uri="jakarta.tags.functions" %>' >"$work/app/invalid.jsp"
reject 'conflicting taglib prefix c'
echo '<%@ taglib prefix="fn" uri="jakarta.tags.functions" %>${fn:replace(param.x, "x")}' >"$work/app/invalid.jsp"
reject 'JSTL replace expects 3 arguments'
echo '<%@ taglib prefix="fn" uri="jakarta.tags.functions" %>${fn:split(param.x, ",")}' >"$work/app/invalid.jsp"
reject 'JSTL split requires join or length'
echo '<%@ taglib prefix="fn" uri="jakarta.tags.functions" %>${fn:trim(fn:trim(param.x)}' >"$work/app/invalid.jsp"
reject 'unclosed JSTL argument'
reject_tag() {
    printf '<%%@ taglib prefix="c" uri="jakarta.tags.core" %%>\n%s\n' "$1" >"$work/app/invalid.jsp"
    reject "/invalid.jsp:2: $2"
}
reject_tag '<c:if>text</c:if>' 'missing c:if test'
reject_tag '<c:if test="true">' 'unclosed JSTL action c:if'
reject_tag '<c:when test="true">x</c:when>' 'c:when requires an enclosing choose'
reject_tag '<c:choose><c:otherwise/></c:choose>' 'otherwise requires a preceding when'
reject_tag '<c:choose><c:when test="false"/><c:otherwise/><c:when test="true"/></c:choose>' 'otherwise must be last'
reject_tag '<c:choose>stray<c:when test="true"/></c:choose>' 'unexpected content inside choose'
reject_tag '<c:if test="true"></c:choose>' 'expected closing tag c:if'
cp tests/fixtures/functions.jsp tests/fixtures/objects.jsp tests/fixtures/conditions.jsp "$work/app/"
rm "$work/app/invalid.jsp"
package
for version in 8 11 17 21 25; do
    "$cli" compile --java-version "$version" "$work/app.war" -o "$work/app.wasm"
done
echo 'PASS JSP translation and diagnostics'
