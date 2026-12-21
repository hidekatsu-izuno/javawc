<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><% int visits = 0; %>
<c:set var="saved" scope="request">  before:<% visits++; %><%= visits %>|<c:set var="inner">  <%= "<a&>" %>  </c:set>${inner}  </c:set>
saved=[${requestScope.saved}] inner=[${pageScope.inner}] visits=<%= visits %>
<c:set var="escape" value="${param.raw == null}"/><c:out value="${param.q}" escapeXml="${escape}">  <c:set var="escape" value="false"/><% visits++; %><%= "<x & y>" %>:${inner}  </c:out>|<%= visits %>|${escape}
<c:catch var="failure"><c:set var="saved" scope="request">discard<% visits++; if (visits > 0) throw new IllegalStateException(); %></c:set></c:catch>
restored=<%= out == pageContext.getOut() %>|${requestScope.saved}|${not empty failure}|<%= visits %>
<c:if test="${empty param.q}"><c:out value="${null}">  <%= "<last>" %>  </c:out></c:if>
