<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="core" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %><core:if test="${param.forward}"><jsp:forward page="/hello.jsp"/></core:if>start
<core:if test="${not empty param.x}">value=<core:out value="${param.x}"/><core:if test="${f:contains(param.x, 'a')}">+a</core:if></core:if>
<core:choose>
  <core:when test="${param.x == null}">missing</core:when>
  <core:when test="${param.x eq ''}">blank</core:when>
  <core:when test="${f:startsWith(param.x, 'a')}">first<core:choose><core:when test="${param.x ne 'abc'}">-other</core:when><core:otherwise>-abc</core:otherwise></core:choose></core:when>
  <core:when test="${f:contains(param.x, 'b')}">second</core:when>
  <core:otherwise>fallback</core:otherwise>
</core:choose>
<core:choose><core:when test="${param.x != null}">present</core:when></core:choose>
<core:if test="true">literal</core:if><core:if test="false">skipped</core:if>
${param.x == ''}|${param.x eq null}|${param.x != 'x==y'}|${f:trim(param.x) eq 'abc'}
end
