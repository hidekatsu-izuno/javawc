<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><fmt:setLocale value="${param.lang}"/><fmt:setBundle basename="JspMessages" scope="request"/>
<fmt:message key="hello"><fmt:param value="${param.name}"/><c:if test="${not empty param.other}"><fmt:param> ${param.other} </fmt:param></c:if></fmt:message>
<fmt:message> literal </fmt:message>|<fmt:message key="${param.key}"/>
<fmt:bundle basename="JspMessages" prefix="app."><fmt:message key="title"/><fmt:bundle basename="JspMessages"><fmt:message key="literal"/></fmt:bundle><fmt:message key="title"/></fmt:bundle>
<fmt:message key="app.title" var="title" scope="request"/>${requestScope.title}
