<%@ page contentType="text/plain;charset=UTF-8" session="false" %>before(<jsp:include page="/WEB-INF/${param.target}.jsp?x=base">
    <jsp:param name="x" value="(${param.x})-${param.y}"/>
    <jsp:param name="symbols" value="${param.x}${param.y}"/>
</jsp:include>)after=${param.x}
