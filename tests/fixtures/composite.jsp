<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %><c:set var="label" value="prefix-${param.x}:${param.y}-suffix"/>label=<c:out value="${label}"/>
<c:set var="whole" value="${paramValues.x}"/>array=${fn:length(whole)}:${whole[1]}
<c:set var="adjacent" value="${param.x}${param.y}"/><c:set var="blank" value="${null}${param.absent}"/>adjacent=[${adjacent}]:${blank == null}:${fn:length(blank)}
constants=<c:out value="begin${2+3}:${false}:${null}${'end'}"/>|<c:out value="a${param['x}y']}b${param.x}c"/>|<c:out value="${param.absent}" default="unknown(${param.x})"/>
escaped=<c:out value="literal=\${param.x};actual=${param.x}"/>
<c:if test="tr${'ue'}">condition</c:if>
<c:forEach var="item" items="head,${param.x},${param.y},tail"><c:out value="[${item}]"/></c:forEach>
<c:url var="url" value="search/${param.y}"><c:param name="q-${param.y}" value="${param.x} ${param.y}"/></c:url>url=${url}
<c:set target="${requestScope}" property="attr-${param.y}" value="value-${param.x}"/>property=${requestScope['attr-' += param.y]}
<c:catch var="failure"><c:out value="first-${param.x}-${1%0}"/></c:catch>caught=${not empty failure}
dynamic=<c:out value="&lt;${param.x}" escapeXml="${param.escape}"/>|<c:out value="&amp;" escapeXml="${not empty param.x}"/>|<c:out value="&amp;" escapeXml="tr${param.tail}"/>
fallback=<c:out value="${param.absent}" default="&amp;${param.y}" escapeXml="${param.escape}"/>
<c:set var="flag" value="${true}"/>body=<c:out value="${param.x}" escapeXml="${flag}"><c:set var="flag" value="${false}"/><c:if test="${not flag}">&amp;${param.y}</c:if></c:out>:${flag}
<c:set var="flag" value="${false}"/>null=<c:out value="${null}" escapeXml="${flag}"><c:set var="flag" value="${true}"/>&amp;${param.x}</c:out>:${flag}
<c:catch var="badEscape"><c:out value="ignored" escapeXml="${1%0}"/></c:catch>error=${not empty badEscape}
