<%@ page errorPage="/failure.jsp" contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %><c:set var="failure" value="outer" scope="request"/><c:set var="failure" value="previous"/>
<c:catch var="failure">before=${failure};<c:set var="state" value="started"/>${fn:substring('abcdef',param.start,4)}<c:set var="state" value="finished"/></c:catch>|${state}|${not empty pageScope.failure}|${requestScope.failure}
<c:catch var="outer"><c:catch var="inner">X${fn:substring('a','bad',1)}lost</c:catch>Y${not empty inner}</c:catch>Z${empty outer}
<c:catch>quiet${fn:substring('foo','invalid',2)}lost</c:catch>done
<c:set var="captured"><c:catch var="nested"> A${fn:substring('foo',param.start,2)}B </c:catch></c:set>[${captured}]:${not empty nested}
<c:catch var="caught"><c:forEach var="n" begin="1" end="2">${n}${fn:substring('xyz',param.start,2)}</c:forEach></c:catch>:${empty n}:${not empty caught}
<c:set var="failure" value="prior"/><c:catch var="failure"/>cleared=${empty pageScope.failure}:${failure}
