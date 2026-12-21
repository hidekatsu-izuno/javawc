<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="app" uri="urn:javawc:script-classic" %><% int count = 0; %>before:<app:run mode="${param.mode}"><%
count++;
if ("throw".equals(request.getParameter("mode"))) throw new IllegalArgumentException("body");
%><%= count %>:${step}:<%= pageContext.getOut() == out %></app:run>:after=<%= count %>:<%= pageContext.getOut() == out %>
<app:run mode="direct"><jsp:body><app:run mode="direct"><% count++; %>nested:<%= count %></app:run></jsp:body></app:run>
