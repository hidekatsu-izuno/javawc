<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:set var="n" value="prior"/>
numbers=<c:forEach var="n" varStatus="s" begin="1" end="6" step="2">[${n}:${s.current}:${s.index}:${s.count}:${s.first}:${s.last}:${s.begin}:${s.end}:${s.step}]</c:forEach>|${empty n}
tokens=<c:forTokens items="${param.x}" delims=",;" var="tok" varStatus="t"><c:out value="${tok}"/>(${t.index},${t.last},${t.begin},${t.end},${t.step})</c:forTokens>
params=<c:forEach items="${paramValues.x}" var="v" varStatus="p" begin="1" end="4" step="2">${p.index}:${v}:${p.last};</c:forEach>
csv=<c:forEach var="word" items="a,,b, c,">[${word}]</c:forEach>
<c:set var="nested"><c:forEach var="i" begin="0" end="2" varStatus="outer"><c:forEach var="j" begin="0" end="${i}">${outer.count}/${j},</c:forEach></c:forEach></c:set>nested=${nested}
none=<c:forEach begin="3" end="1">bad</c:forEach><c:forEach items="${requestScope.nope}">bad</c:forEach>
<c:set var="stride" value="2"/><c:forTokens items="A,B,C,D,E" delims="," var="part" varStatus="pos" begin="1" end="4" step="${stride}">[${part},${pos.current},${pos.index},${pos.count},${pos.first},${pos.last}]</c:forTokens>
<c:forEach var="i" begin="4" end="4" varStatus="s"><c:if test="${s.first}">first:</c:if><c:if test="${s.last}">last:</c:if>${i}</c:forEach>
