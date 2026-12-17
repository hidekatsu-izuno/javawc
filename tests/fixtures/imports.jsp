<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>
before[<c:import url="importTarget.jsp?x=base" var="saved" scope="request"><c:param name="x" value="${param.value}"/><c:param name="x"> added </c:param></c:import>]after=${requestScope.saved}
capture=<c:set var="result">A<c:import url="/importTarget.jsp?x=second"/>B</c:set>[${result}]
bytes=<c:import url="/importSample.txt" charEncoding="UTF-8"/>|<c:import url="/importSample.txt" charEncoding="${param.encoding}"/>
<c:catch var="failed"><c:import url="${param.path}" var="dynamic"/></c:catch>dynamic=${not empty failed}:[${dynamic}]
<c:catch var="contextError"><c:import context="bad" url="/importTarget.jsp"/></c:catch>context=${not empty contextError}
<c:catch var="readerError"><c:import url="/importTarget.jsp" varReader="source">${not empty source}:${f:substring('abc','bad',1)}</c:import></c:catch>reader=${empty source}:${not empty readerError}
