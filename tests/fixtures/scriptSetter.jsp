<%@ page contentType="text/plain;charset=UTF-8" session="false" %><% int n = 0; %><jsp:useBean id="item" class="fixture.PageBean">
<jsp:setProperty name="item" property="count" value="<%= ++n %>"/>
</jsp:useBean><%= item.getCount() %>|<% for (int i=0; i<2; i++) { %><jsp:setProperty name="item" property="count" value="<%= ++n %>"/><%= item.getCount() %><% } %>
<jsp:setProperty name="item" property="label" value='<%= request.getParameter("q") %>'/><%= item.getLabel() == null %>|<%= item.getLabel() %>|<%= item.getOrder() %>|<%= n %>
