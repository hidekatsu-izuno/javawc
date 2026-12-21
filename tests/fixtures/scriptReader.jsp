<%@ page contentType="text/plain;charset=UTF-8" session="false" import="java.io.*" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%
StringReader source = new StringReader("<A&東京>");
pageContext.setAttribute("source", source);
%>escaped=<c:out value="${source}" default="missing"/>|eof=<%= source.read() %>
<% source.reset(); %>raw=<c:out value="${source}" escapeXml="false">never</c:out>|eof=<%= source.read() %>
<% source.reset(); %><c:set var="copy">[<c:out value="${source}"/>]</c:set>copy=${copy}|eof=<%= source.read() %>
<% source.reset(); int runs = 0; %>script=<c:out value="${source}"><% runs++; %>never</c:out>|runs=<%= runs %>
<% source.close(); %><c:catch var="failed"><c:out value="${source}"/></c:catch>failed=<%= pageContext.getAttribute("failed") instanceof JspException %>
<%
fixture.PageReader partial = new fixture.PageReader();
pageContext.setAttribute("partial", partial);
%><c:catch var="failure"><c:out value="${partial}"/></c:catch>|<%= partial.reads %>|<%= partial.closed %>|<%= ((JspException)pageContext.getAttribute("failure")).getCause() == partial.failure %>
<%
String prefix = "a".repeat(4095);
pageContext.setAttribute("longReader", new StringReader(prefix + "💻&end"));
%><c:set var="longCopy"><c:out value="${longReader}"/></c:set>boundary=<%= (prefix + "💻&amp;end").equals(pageContext.getAttribute("longCopy")) %>
<% pageContext.setAttribute("rawReader", new StringReader(prefix + "💻&end")); %><c:set var="rawCopy"><c:out value="${rawReader}" escapeXml="false"><c:set var="skipped" value="no"/></c:out></c:set>rawBoundary=<%= (prefix + "💻&end").equals(pageContext.getAttribute("rawCopy")) %>|${empty skipped}
