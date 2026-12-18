<%@ page contentType="text/plain;charset=UTF-8" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<fmt:setLocale value="${param.lang}" scope="request"/>
<c:set var="pref" value="${requestScope['jakarta.servlet.jsp.jstl.fmt.locale.request']}"/>
locale=${pref.language}:${pref.country}:${sessionScope['jakarta.servlet.jsp.jstl.fmt.request.charset']}
<fmt:setTimeZone value="Asia/Tokyo"/>
<fmt:parseDate var="date" value="1970-01-01 09:00" pattern="yyyy-MM-dd HH:mm"/>
epoch=${date.time}
<fmt:timeZone value="GMT-05:00">
  <fmt:parseDate var="nested" scope="request" pattern="yyyy-MM-dd HH:mm"> 1970-01-01 <c:out value="00:00"/> </fmt:parseDate>
  <fmt:formatDate value="${nested}" timeZone="UTC" pattern="yyyy-MM-dd HH:mm Z"/>
</fmt:timeZone>
<fmt:parseDate value="Jan 02, 1970" parseLocale="en_US" pattern="MMM dd, yyyy" timeZone="UTC" var="us"/>
us=${us.time}|<fmt:formatDate value="${us}" pattern="MMMM d"/>
<c:catch var="failure"><fmt:parseDate var="date" value="${param.input}" pattern="yyyy-MM-dd" timeZone="UTC"/></c:catch>
input=${not empty failure}:${not empty failure.cause}:${failure.message}:${empty date}:${date.time}
<fmt:parseDate var="nested" scope="request">  </fmt:parseDate>removed=${empty requestScope.nested}
<c:catch var="badStyle"><fmt:formatDate value="${us}" type="${param.kind}" dateStyle="${param.style}" timeStyle="short" timeZone="UTC"/></c:catch>badStyle=${not empty badStyle}:${badStyle.message}
<c:catch var="badDate"><fmt:formatDate value="${us}" type="date" dateStyle="${param.style}"/></c:catch>badDate=${not empty badDate}:${badDate.message}
<c:catch var="parseStyle"><fmt:parseDate value="12:34" type="time" timeStyle="${param.style}" var="clock"/></c:catch>time=${parseStyle.message}
<c:catch var="parseType"><fmt:parseDate value="12:34" type="${param.kind}" var="clock"/></c:catch>type=${parseType.message}
