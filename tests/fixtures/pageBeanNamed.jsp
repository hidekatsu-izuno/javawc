<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><jsp:useBean id="item" class="fixture.PageBean"/>
<jsp:setProperty name="item" property="label">
  <jsp:attribute name="value">  start:<c:set var="seen" value="${param.q}"/><c:out value="${seen}"/>:end  </jsp:attribute>
</jsp:setProperty><jsp:getProperty name="item" property="label"/>|${seen}|
<jsp:setProperty name="item" property="count"><jsp:attribute name="value">  12  </jsp:attribute></jsp:setProperty><jsp:getProperty name="item" property="count"/>|
<jsp:setProperty name="item" property="label"><jsp:attribute name="value" trim="false">  ${param.q}  </jsp:attribute></jsp:setProperty><jsp:getProperty name="item" property="label"/>|${item.order}
