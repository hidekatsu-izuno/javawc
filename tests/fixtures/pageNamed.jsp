<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="app" uri="urn:javawc:mapped" %><app:greet>
  <jsp:attribute name="text">  before${param.q}<c:out value="${param.q}"/>after  </jsp:attribute>
  <jsp:attribute name="number">${2 + 3}</jsp:attribute>
</app:greet>|<app:repeat>
  <jsp:attribute name="skip">${param.skip}</jsp:attribute>
  <jsp:body>[${result}]</jsp:body>
</app:repeat>
