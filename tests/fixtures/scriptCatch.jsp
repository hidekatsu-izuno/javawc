<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%
int count = 0;
String mode = request.getParameter("mode");
Throwable problem = new IllegalArgumentException("reason");
pageContext.setAttribute("failure", "prior");
request.setAttribute("failure", "outer");
%><c:catch var="failure">before=${failure};<%
count++;
if ("throw".equals(mode)) throw (IllegalArgumentException)problem;
%><c:if test="${param.mode == 'inner'}"><c:catch var="nested"><%
count += 10;
if (count > 0) throw new AssertionError("nested");
%>lost</c:catch>nested=<%= pageContext.getAttribute("nested") instanceof AssertionError %></c:if><% count++; %>after</c:catch>
same=<%= pageContext.getAttribute("failure") == problem %>|${empty pageScope.failure}|${requestScope.failure}
<c:catch>quiet<% count++; if (count > 0) throw new RuntimeException(); %>lost</c:catch>
<c:forEach begin="1" end="2" var="i"><c:catch var="loopFailure"><% count++; if (count % 2 == 0) throw new IllegalStateException(); %>ok</c:catch>:${empty pageScope.loopFailure};</c:forEach><%= count %>
<c:catch var="skipped"><c:forEach items="${null}" varStatus="s">${s.missing}</c:forEach></c:catch>skipped=${empty skipped}
<c:forEach begin="1" end="2" varStatus="s"><c:catch var="badStatus">${s.missing}</c:catch>missing=<%= pageContext.getAttribute("badStatus") instanceof jakarta.el.PropertyNotFoundException %>:${s.count}
<c:catch var="badIndex">${s[empty param.mode ? 'index' : param.mode]}</c:catch>indexed=<%= pageContext.getAttribute("badIndex") instanceof jakarta.el.PropertyNotFoundException %>
</c:forEach>
