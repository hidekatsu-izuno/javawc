<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><% int result = 0; String input = request.getParameter("q"); %><c:if test="${not empty param.q}" var="hasInput"><% result += 1; %>value=<%= input %></c:if>|${hasInput}|<c:choose>
<c:when test="${param.q == 'first'}"><% result += 10; %>first:<%= result %></c:when>
<c:when test="${hasInput}"><c:if test="${param.q != 'skip'}"><% result += 20; %>other:<%= result %></c:if></c:when>
<c:otherwise><% result += 30; %>absent:<%= result %></c:otherwise>
</c:choose>|<%= result %>
