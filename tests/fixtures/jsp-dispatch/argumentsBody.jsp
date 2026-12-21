<%@ page contentType="text/plain;charset=UTF-8" session="false" %>start=${param.x}
<jsp:include page="/WEB-INF/arguments.jsp?x=path" flush="false">
    <jsp:param name="x"><jsp:attribute name="value">  ${param.q}  </jsp:attribute></jsp:param>
    <jsp:param name="x" value="fixed"/>
    <jsp:param><jsp:attribute name="name"> a b </jsp:attribute><jsp:attribute name="value">a b+c</jsp:attribute></jsp:param>
    <jsp:param name="empty"><jsp:attribute name="value"/></jsp:param>
    <jsp:param name="symbols"><jsp:attribute name="value">&=/?+%</jsp:attribute></jsp:param>
</jsp:include>end=${param.x}|${paramValues.x[1]}|${param.symbols == null}
