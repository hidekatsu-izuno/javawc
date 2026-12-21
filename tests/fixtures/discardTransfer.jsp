<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="x" uri="jakarta.tags.xml" %>start|
<c:if test="${param.from == 'url'}"><c:url value="/next">ignored<jsp:forward page="/WEB-INF/view.jsp"><jsp:param name="name" value="url"/></jsp:forward>lost</c:url></c:if>
<c:if test="${param.from == 'message'}"><fmt:message key="unused">ignored<jsp:forward page="/WEB-INF/view.jsp"><jsp:param name="name" value="message"/></jsp:forward>lost</fmt:message></c:if>
<c:if test="${param.from == 'number'}"><fmt:formatNumber>123<jsp:forward page="/WEB-INF/view.jsp"><jsp:param name="name" value="number"/></jsp:forward>lost</fmt:formatNumber></c:if>
<c:if test="${param.from == 'parse'}"><x:parse var="doc"><r/><jsp:forward page="/WEB-INF/view.jsp"><jsp:param name="name" value="parse"/></jsp:forward></x:parse></c:if>
<c:url value="/next"><c:if test="${param.from == 'nested'}"><jsp:forward page="/WEB-INF/writerChild.jsp"/></c:if><c:param name="q" value="ok"/></c:url>|end
