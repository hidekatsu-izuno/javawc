<%@ page contentType="text/plain;charset=UTF-8" session="false" import="jakarta.servlet.jsp.jstl.core.LoopTagStatus" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%
int total = 0;
LoopTagStatus saved = null;
pageContext.setAttribute("numbers", new int[]{2,3,5,7,11,13});
%><c:forEach items="${numbers}" var="n" varStatus="pos" begin="1" end="4" step="2"><%
LoopTagStatus s = (LoopTagStatus)pageContext.getAttribute("pos");
total += ((Integer)s.getCurrent()).intValue();
%><%= saved == null || saved == s %>:${n}/${pos.index}/${pos.count}/${pos.first}/${pos.last}/${pos.begin}/${pos.end}/${pos.step}:<%= total %>|<% saved = s; %></c:forEach>
saved=<%= saved.getIndex() %>/<%= saved.getCount() %>|clear=<%= pageContext.getAttribute("n") == null && pageContext.getAttribute("pos") == null %>
<c:forTokens items="${param.words}" delims=",;" var="token" varStatus="t"><% total++; %>${token}/${t.index}/${t.last}:<%= total %>|</c:forTokens>
<c:forEach begin="2" end="3" varStatus="range"><% total++; %>${range.current}/${range.step}/${range.last}:<%= total %>|</c:forEach>
<c:forEach items="${paramValues.word}" var="word"><% total++; %>${word}:<%= total %>|</c:forEach>
<% fixture.ScriptIterator it = new fixture.ScriptIterator(); pageContext.setAttribute("it", it); %><c:forEach items="${it}" var="elem" varStatus="p">${elem}/${p.last}/<%= it.probes() %><% if (request.getParameter("consume") != null) { out.print(it.next()); } %>|</c:forEach>probes=<%= it.probes() %>
<% fixture.ScriptIterator ordinary = new fixture.ScriptIterator(); pageContext.setAttribute("plain", ordinary); %><c:forEach items="${plain}" var="item" end="0">${item}</c:forEach>plain=<%= ordinary.probes() %>
