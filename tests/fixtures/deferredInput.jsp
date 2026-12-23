<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>items=<c:forEach items="#{source}" varStatus="s">[${s.current}]</c:forEach>
tokens=<c:forTokens items="#{words}" delims="," begin="1" varStatus="s">[${s.current}]</c:forTokens>
script=<c:forEach items="#{source}" varStatus="s"><%= ((jakarta.servlet.jsp.jstl.core.LoopTagStatus)pageContext.findAttribute("s")).getCurrent() %></c:forEach>
