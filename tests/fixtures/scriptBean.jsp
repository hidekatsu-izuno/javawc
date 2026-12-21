<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%
int runs = 0;
fixture.PageBean original = new fixture.PageBean();
original.setLabel("existing");
if (request.getParameter("existing") != null) request.setAttribute("widget", original);
%><jsp:useBean id="widget" scope="request" class="fixture.PageBean"><%
runs++;
widget.setCount(9);
%><jsp:setProperty name="widget" property="label" value="new"/><%= widget == request.getAttribute("widget") %>:${widget.label}:${widget.count}|<c:if test="${not empty param.remove}"><% request.removeAttribute("widget"); %></c:if></jsp:useBean><%= runs %>:<%= widget == original %>:<%= widget.getLabel() %>:<%= widget.getCount() %>:${empty requestScope.widget}
<jsp:useBean id="local" class="fixture.PageBean"><% local.setCount(widget.getCount() + 1); %></jsp:useBean><%= local == pageContext.getAttribute("local") %>:${local.count}
