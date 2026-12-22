<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:set var="req" value="${pageContext.request}"/><c:set var="conn" value="${req.servletConnection}"/>request=${not empty pageContext.request.requestId}:${req.requestId == pageContext.request.requestId}:${empty pageContext.request.protocolRequestId}
connection=${not empty conn.connectionId}:${conn.protocol == req.protocol}:${empty conn.protocolConnectionId}:${pageContext.request.servletConnection.secure}
principal=${pageContext.request.userPrincipal == null}:${req.userPrincipal.name}
trailers=${pageContext.request.trailerFieldsReady}:${empty pageContext.request.trailerFields}
