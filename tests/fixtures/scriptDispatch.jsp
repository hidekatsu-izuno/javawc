<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%
String target = "/WEB-INF/view.jsp";
String value = request.getParameter("q");
int calls = 0;
if ("yes".equals(request.getParameter("go"))) { %>discard<jsp:forward page="<%= target %>"><jsp:param name="name" value="<%= value %>"/></jsp:forward>unreachable<% }
for (int i=0; i<2; i++) { %>[<jsp:include page="<%= target %>"><jsp:param name="name" value="<%= value + (++calls) %>"/></jsp:include>]<% } %>|<%= calls %>
<jsp:include page="/WEB-INF/arguments.jsp?x=base"><jsp:param name="x" value="<%= ++calls %>"/><jsp:param name="x" value="${param.q}"/><jsp:param name="x" value="<%= ++calls %>"/></jsp:include>|<%= calls %>
