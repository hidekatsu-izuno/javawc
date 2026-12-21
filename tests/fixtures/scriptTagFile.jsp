<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="f" tagdir="/WEB-INF/tags" %>
<% int n = 0; String label = request.getParameter("q"); %>
<f:args text="<%= label %>" count="<%= ++n %>" key="<%= ++n %>">child-${param.q}</f:args>
<f:args count="<%= ++n %>"><jsp:attribute name="text">test:<%= ++n %></jsp:attribute><jsp:attribute name="key"><%= ++n %></jsp:attribute></f:args>
<%= n %>
<% for (int i = 0; i < 2; ++i) { %><f:args text="fixed" count="7"/><% } %>
<f:args count="<%= ++n %>"><jsp:attribute name="text"><f:args text="<%= label %>" count="<%= ++n %>"/></jsp:attribute></f:args>
