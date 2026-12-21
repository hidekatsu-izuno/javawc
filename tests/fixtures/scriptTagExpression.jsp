<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="t" uri="urn:javawc:script-classic" %><%@ taglib prefix="a" uri="urn:javawc:named-attrs" %>
<% String label = request.getParameter("q"); int n = 0; %>
<a:probe count="<%= ++n %>" text="<%= label %>"/>
<t:run mode='<%= "direct" %>' title="<%= ++n %>"><%= ++n %></t:run>
<a:probe count="<%= ++n %>"><jsp:attribute name="text">seen:<%= pageContext.getAttribute("setterCount") %></jsp:attribute></a:probe>
