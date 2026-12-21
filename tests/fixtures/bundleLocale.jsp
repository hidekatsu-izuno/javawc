<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<c:if test="${not empty param.fallback}"><c:set var="jakarta.servlet.jsp.jstl.fmt.fallbackLocale.request" scope="request" value="${param.fallback}"/></c:if>
<fmt:setBundle basename="JspMessages" var="labels"/>
locale=${labels.locale.language}:${labels.locale.country}
title=${labels.resourceBundle['app.title']}|${labels.resourceBundle[param.key]}|${labels.resourceBundle.absent}
keys=${labels.resourceBundle[17]}|${labels.resourceBundle[true]}|${labels.resourceBundle[param.key == 'app.title' ? 'app.title' : 'absent']}
<fmt:message key="app.title" bundle="${labels}"/>
<fmt:setBundle basename="NoSuchJspBundle" var="missing"/>
missing=${empty missing}:${empty missing.locale}:${empty missing.resourceBundle}
