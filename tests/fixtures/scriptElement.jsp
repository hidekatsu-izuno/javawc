<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%
String tag = "start";
String value = request.getParameter("q");
int n = 0;
%><jsp:element name="<%= tag %>" title="<%= value %>" data="<%= ++n %>" x="${param.q}"><jsp:attribute name="optional" omit="<%= value == null %>">abc</jsp:attribute><jsp:body><% tag = "end"; %><%= n %></jsp:body></jsp:element>|<%= n %>
<jsp:element name='<%= "item" + (++n) %>' value="<%= n %>">body</jsp:element>
<jsp:element name="fixed"><%= ++n %></jsp:element>
<% for (int i = 0; i < 2; i++) { %><jsp:element name='<%= "row" + i %>' id="<%= i %>"/><% } %>
<% try { %><jsp:element name="broken" a="<%= ++n %>" b="<%= Integer.parseInt(tag) %>"/><% } catch (NumberFormatException ex) { %>caught:<%= n %><% } %>
<jsp:element name="pre-${param.q}" num="<%= ++n %>"><jsp:attribute name="custom" omit="${empty param.q}">  before ${param.q} after  </jsp:attribute><jsp:body><jsp:element name='<%= "inner" + (++n) %>' data="${param.q}"><%= n %></jsp:element></jsp:body></jsp:element>
<jsp:element name="<%= tag %>"><jsp:attribute name="maybe" omit='<%= request.getParameter("q") == null %>' trim="false">  x ${param.q}  </jsp:attribute><jsp:body><%= ++n %></jsp:body></jsp:element>
