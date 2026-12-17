<%@ page contentType="text/plain;charset=UTF-8" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
before=${pageContext.request.characterEncoding}
<c:if test="${not empty header.saved}"><c:set scope="session" var="jakarta.servlet.jsp.jstl.fmt.request.charset" value="${header.saved}"/></c:if>
<c:catch var="error"><c:choose><c:when test="${not empty header.encoding}"><fmt:requestEncoding value="${header.encoding}"/></c:when><c:otherwise><fmt:requestEncoding/></c:otherwise></c:choose></c:catch>
after=${pageContext.request.characterEncoding}:${not empty error}:${not empty error.cause}:${param.q}
