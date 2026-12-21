<%@ page contentType="text/plain;charset=UTF-8" session="false" %><% int n = 0; String q = request.getParameter("q"); %>
<jsp:element name="div"><jsp:attribute name="data">  <%= ++n %>|<%= q %>  </jsp:attribute><jsp:attribute name="other" omit="<%= q == null %>"><% n += 2; %>data<%= n %></jsp:attribute><jsp:body><%= n %></jsp:body></jsp:element>
<jsp:include><jsp:attribute name="page"><%= "/WEB-INF/view.jsp" %></jsp:attribute><jsp:body><jsp:param name="name"><jsp:attribute name="value">a<%= ++n %></jsp:attribute></jsp:param></jsp:body></jsp:include>
<jsp:include page="/WEB-INF/arguments.jsp"><jsp:param name="x" value="<%= ++n %>"/><jsp:param name="x"><jsp:attribute name="value">b<%= ++n %></jsp:attribute></jsp:param></jsp:include>
<jsp:useBean id="item" class="fixture.PageBean"/>
<jsp:setProperty name="item" property="label"><jsp:attribute name="value">   <%= " local " %><%= n %><%= " " %>   </jsp:attribute></jsp:setProperty>[<%= item.getLabel() %>]
<jsp:setProperty name="item" property="count"><jsp:attribute name="value"><%= ++n %></jsp:attribute></jsp:setProperty><%= item.getCount() %>
<% for (int j=0; j<2; j++) { %><jsp:element name="row"><jsp:attribute name="data" trim="false">  <%= j %>:<%= ++n %>  </jsp:attribute></jsp:element><% } %>
