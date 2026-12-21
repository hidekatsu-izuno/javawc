<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="app" uri="urn:javawc:script-classic" %>
<% String mode = "direct"; int n = 0; %>
<app:run><jsp:attribute name="mode"><%= mode %></jsp:attribute><jsp:attribute name="data">item<%= ++n %></jsp:attribute><jsp:body><%= ++n %></jsp:body></app:run>|<%= n %>
<app:run><jsp:attribute name="mode"><%= "repeat" %></jsp:attribute><jsp:body><%= ++n %></jsp:body></app:run>|<%= n %>
<app:run><jsp:attribute name="mode"><%= "empty" %></jsp:attribute><jsp:body>ignored</jsp:body></app:run>
<%@ taglib prefix="a" uri="urn:javawc:named-attrs" %>
<a:probe><jsp:attribute name="count"><%= ++n %></jsp:attribute><jsp:attribute name="text"><%= pageContext.getAttribute("setterCount") %>|${setterCount}</jsp:attribute></a:probe>
<app:run mode="direct"><jsp:body><a:probe><jsp:attribute name="count"><%= ++n %></jsp:attribute><jsp:attribute name="text">nested <%= n %></jsp:attribute></a:probe></jsp:body></app:run>
