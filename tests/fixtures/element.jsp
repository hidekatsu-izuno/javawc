<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<c:set var="tag" value="span"/>
<jsp:element name="pre-${tag}" title="${param.q}" id="id">
  <jsp:attribute name="data">  abc ${param.q} xyz  </jsp:attribute>
  <jsp:attribute name="hidden" omit="${empty param.q}"><c:set var="seen" value="yes"/><c:out value="${param.q}"/></jsp:attribute>
  <jsp:body> ${seen} <c:set var="tag" value="end"/><jsp:element name="br"/><jsp:element name="fixed" q="first" a="second" b="last"/> </jsp:body>
</jsp:element>
<jsp:element name="outer"><jsp:element name="x-${param.q}">body</jsp:element></jsp:element>
<jsp:element name="img"><jsp:attribute name="alt" trim="false">  spaces  </jsp:attribute></jsp:element>
<jsp:element name="empty"><jsp:body/></jsp:element>
<c:catch var="error"><jsp:element name="bad" x="${1%0}"/></c:catch>caught=${not empty error}
