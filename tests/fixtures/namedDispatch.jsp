<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
before(<jsp:include flush="false">
  <jsp:attribute name="page">
    <c:set var="target" value="arguments"/>/WEB-INF/${target}.jsp?x=base
  </jsp:attribute>
  <jsp:body>
    <jsp:param name="x" value="${param.q}"/>
    <jsp:param name="x"><jsp:attribute name="value"><c:set var="visits" value="${visits + 1}"/><c:if test="${visits == 1}">${target}</c:if></jsp:attribute></jsp:param>
    <jsp:param name="x" value="${visits}"/>
  </jsp:body>
</jsp:include>)after=${target}
<jsp:include><jsp:attribute name="page"> /WEB-INF/arguments.jsp </jsp:attribute></jsp:include>
