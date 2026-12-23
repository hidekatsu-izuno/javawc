<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>custom=<c:forEach items="#{source}" var="row" varStatus="s">[${s.current}:${row}]</c:forEach>
implicit=<c:forEach items="#{paramValues.q}" var="row">[${row}]</c:forEach>
