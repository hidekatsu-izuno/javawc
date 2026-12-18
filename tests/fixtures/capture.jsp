<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %><c:set var="result" value="old"/>
start<c:set var="result">
  <b>${result}</b><c:choose><c:when test="${empty param.x}">empty</c:when><c:otherwise><c:out value="${param.x}"/></c:otherwise></c:choose>
  <c:set var="inner" scope="request"> [<c:out value="${param.x}" default="none"/>] </c:set>${inner}
</c:set>end=[${result}]:${requestScope.inner}
<c:set var="mark" value="before"/><c:out value="${param.x}">   <c:set var="mark" value="ran"/><c:out value="${param.y}"> &amp;<c:if test="${empty param.y}">first</c:if> </c:out>   </c:out>|${mark}
<c:set var="buffer"><c:out value="${null}" escapeXml="false"><c:if test="${not empty param.x}" var="has"> ${param.x} </c:if><c:remove var="mark"/></c:out></c:set>[${buffer}]:${empty mark}:${has}
<c:set var="ignored"><c:if test="false">discard</c:if></c:set>empty=${ignored == null}|${f:length(ignored)}
<c:out value="${param.x}"> ${param.y} </c:out>|<c:out value="${null}">  <span>&</span>  </c:out>
<c:set var="captured">x<jsp:include page="/WEB-INF/writerChild.jsp" flush="true"/>y</c:set>include=[${captured}]:${pageContext.response.committed}
<c:if test="${param.go}">discard<c:set var="part">before<jsp:forward page="/WEB-INF/writerChild.jsp"/>after</c:set>unreachable</c:if>
