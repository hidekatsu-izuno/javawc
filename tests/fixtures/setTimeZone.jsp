<%@ page contentType="text/plain;charset=UTF-8" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<fmt:setTimeZone value="${param.zone}" var="zone"/>
zone=${zone.ID}:${zone.rawOffset}:${zone.DSTSavings}
<fmt:setTimeZone value="${zone}" var="alias" scope="request"/>
<c:set target="${alias}" property="ID" value="custom"/>
shared=${pageScope.zone.ID}:${requestScope.alias.ID}
<fmt:setTimeZone value="GMT+05:45"/>
<fmt:setTimeZone value="${param.zone}" scope="request"/>
<fmt:setTimeZone value="Asia/Tokyo" scope="session"/>
<fmt:setTimeZone value="UTC" scope="application"/>
config=${pageScope['jakarta.servlet.jsp.jstl.fmt.timeZone.page'].ID}:${requestScope['jakarta.servlet.jsp.jstl.fmt.timeZone.request'].ID}:${sessionScope['jakarta.servlet.jsp.jstl.fmt.timeZone.session'].ID}:${applicationScope['jakarta.servlet.jsp.jstl.fmt.timeZone.application'].ID}
<c:catch var="bad"><fmt:setTimeZone value="${42}" var="wrong"/></c:catch>invalid=${not empty bad}
