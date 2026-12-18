<%@ page contentType="text/plain;charset=UTF-8" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<c:if test="${not empty param.lang}"><fmt:setLocale value="${param.lang}" scope="request"/></c:if>
<c:if test="${not empty param.fallback}"><c:set var="jakarta.servlet.jsp.jstl.fmt.fallbackLocale.request" scope="request" value="${param.fallback}"/></c:if>
number=<fmt:formatNumber value="1234.5" pattern="#,##0.00"/>
<fmt:parseDate var="epoch" value="1970-01-01" pattern="yyyy-MM-dd" parseLocale="en_US" timeZone="UTC"/>
month=<fmt:formatDate value="${epoch}" pattern="MMMM" timeZone="UTC"/>
<c:catch var="failed"><fmt:parseNumber var="amount" value="12,5"/></c:catch>
parsed=${amount}:${not empty failed}:${failed.message}
<c:catch var="failedDate"><fmt:parseDate var="date" value="1970-01-01" pattern="yyyy-MM-dd"/></c:catch>date=${failedDate.message}
