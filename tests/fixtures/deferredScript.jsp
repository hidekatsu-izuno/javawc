<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%
jakarta.el.ELContext context = pageContext.getELContext();
jakarta.el.VariableMapper variables = context.getVariableMapper();
jakarta.el.ValueExpression original = variables.resolveVariable("row");
%><c:forEach items="#{paramValues.q}" var="row" varStatus="s">value=[${row}] page=[${pageScope.row}] current=[${s.current}] mapper=<%= variables.resolveVariable("row") != null %> ref=<%= variables.resolveVariable("row").getValue(context).toString() %>
</c:forEach>after=<%= variables.resolveVariable("row")==original %>
<c:forTokens items="#{param.q}" delims="," var="row" varStatus="s">token=[${row}] page=[${pageScope.row}] current=[${s.current}] mapper=<%= variables.resolveVariable("row") != null %>
</c:forTokens>after=<%= variables.resolveVariable("row")==original %>
<% request.setAttribute("source", new String[]{"initial"}); %><c:forEach items="#{source}" var="row">${row}<% request.setAttribute("source", new String[]{"replacement"}); %>:${row}</c:forEach>
