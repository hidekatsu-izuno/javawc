<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:set var="calls" value="${0}"/>request=${pageContext.request[(calls=calls+1;param.req)]}:${calls}
response=${pageContext['response'][param.res]}
connection=${pageContext.request.servletConnection[param.conn]}
context=${pageContext.servletContext[param.app]}
principal=${pageContext.request.userPrincipal[param.ignored] == null}
absent=${pageContext.request[param.absent] == null}
<c:set var="saved" value="${pageContext.request}"/><c:set var="conn" value="${saved.servletConnection}"/><c:set var="saved" scope="request" value="${pageContext.response}"/>saved=${saved[param.req]}:${pageScope.saved[param.req]}:${requestScope.saved[param.res]}:${conn[param.conn]}
<c:set var="saved" value="${{'method':'map','contentLengthLong':'long','requestURI':'uri'}}"/>map=${saved[param.req]}
<c:set var="saved" value="${['first','second']}"/>list=${saved[param.position]}
