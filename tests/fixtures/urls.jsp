<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:if test="${param.go}">discard<c:redirect url="/next?prior=v"><c:param name="from" value="${param.q}"/></c:redirect>unreachable</c:if>
plain=<c:url value="other.jsp"/>|<c:url value="/top"/>|<c:url context="/" value="/here"/>|<c:url context="/else" value="/there"/>
absolute=<c:url value="https://example.org/page?start=1"><c:param name="q" value="${param.q}"/></c:url>
<c:url var="link" value="/view?old=one&amp;two=2"><c:param name="a b" value="${param.q}"/><c:param name="a b">  <c:out value="${param.q}" default="body &amp;"/>  </c:param><c:param name="" value="ignore"/></c:url>raw=${link}|escaped=<c:out value="${link}"/>
<c:url var="repeated" scope="request" value="find"><c:forEach var="item" items="${paramValues.q}"><c:param name="q" value="${item}"/></c:forEach><c:if test="${not empty param.name}"><c:param name="${param.name}" value="ok"/></c:if></c:url>repeat=${requestScope.repeated}
<c:set var="nested"><c:url value="/outer"><c:param name="to"><c:url value="/inner"><c:param name="n" value="x + y"/></c:url></c:param></c:url></c:set>nested=${nested}
