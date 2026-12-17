<%@ page contentType="text/plain;charset=UTF-8" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<fmt:setTimeZone value="Asia/Tokyo" scope="session"/>
<fmt:formatDate value="${stamp}" pattern="yyyy-MM-dd HH:mm Z" var="saved"/>
session=${saved}
<fmt:setTimeZone value="GMT+05:45" scope="request"/>
request=<fmt:formatDate value="${stamp}" pattern="yyyy-MM-dd HH:mm Z"/>
<fmt:setTimeZone value="UTC"/>
page=<fmt:formatDate value="${stamp}" pattern="yyyy-MM-dd HH:mm Z"/>
<fmt:timeZone value="GMT-07:00"> outer=<fmt:formatDate value="${stamp}" pattern="yyyy-MM-dd HH:mm Z"/>
<fmt:timeZone value="GMT+02:00">inner=<fmt:formatDate value="${stamp}" pattern="yyyy-MM-dd HH:mm Z"/></fmt:timeZone>
again=<fmt:formatDate value="${stamp}" pattern="yyyy-MM-dd HH:mm Z" timeZone="${param.zone}"/> </fmt:timeZone>
<fmt:setTimeZone value="GMT+03:30" var="other"/>
explicit=<fmt:formatDate value="${stamp}" pattern="${param.pattern}" timeZone="${other}"/>
styles=<fmt:formatDate value="${stamp}" dateStyle="short"/>|<fmt:formatDate value="${stamp}" type="time" timeStyle="short"/>|<fmt:formatDate value="${stamp}" type="both"/>
<fmt:formatDate value="${missing}" var="saved"/>missing=${empty saved}
