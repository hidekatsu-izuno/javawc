<%@ page contentType="text/plain;charset=UTF-8" session="false" %>start=${param.x}
<jsp:include page="/WEB-INF/arguments.jsp?x=path" flush="false">
    <jsp:param name="x" value="${param.q}"/>
    <jsp:param name="x" value="fixed"/>
    <jsp:param name="a b" value="a b+c"/>
    <jsp:param name="empty" value=""/>
    <jsp:param name="symbols" value="&=/?+%"/>
</jsp:include>end=${param.x}|${paramValues.x[1]}|${param.symbols == null}
