<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:set var="n" value="prior"/>
numbers=<c:forEach var="n" varStatus="s" begin="1" end="6" step="2">[${n}:${s.current}:${s.index}:${s.count}:${s.first}:${s.last}:${s.begin}:${s.end}:${s.step}]</c:forEach>|${empty n}
tokens=<c:forTokens items="${param.x}" delims=",;" var="tok" varStatus="t"><c:out value="${tok}"/>(${t.index},${t.last},${t.begin},${t.end},${t.step})</c:forTokens>
params=<c:forEach items="${paramValues.x}" var="v" varStatus="p" begin="1" end="4" step="2">${p.index}:${v}:${p.last};</c:forEach>
csv=<c:forEach var="word" items="a,,b, c,">[${word}]</c:forEach>
<c:set var="nested"><c:forEach var="i" begin="0" end="2" varStatus="outer"><c:forEach var="j" begin="0" end="${i}">${outer.count}/${j},</c:forEach></c:forEach></c:set>nested=${nested}
none=<c:forEach begin="3" end="1">bad</c:forEach><c:forEach items="${requestScope.nope}">bad</c:forEach>
<c:set var="stride" value="2"/><c:forTokens items="A,B,C,D,E" delims="," var="part" varStatus="pos" begin="1" end="4" step="${stride}">[${part},${pos.current},${pos.index},${pos.count},${pos.first},${pos.last}]</c:forTokens>
<c:forEach var="i" begin="4" end="4" varStatus="s"><c:if test="${s.first}">first:</c:if><c:if test="${s.last}">last:</c:if>${i}</c:forEach>
<c:set var="negative" value="-1"/><c:set var="zero" value="0"/>
<c:catch var="badBegin"><c:forEach begin="${negative}" end="2">unexpected</c:forEach></c:catch>begin=${badBegin}
<c:catch var="badEnd"><c:forTokens items="A,B" delims="," end="${negative}">unexpected</c:forTokens></c:catch>end=${badEnd}
<c:catch var="badStep"><c:forEach begin="0" end="2" step="${zero}">unexpected</c:forEach></c:catch>step=${badStep}
<c:catch var="badStride"><c:forTokens items="A,B" delims="," step="${negative}">unexpected</c:forTokens></c:catch>stride=${badStride}
<c:set var="bad" value="bad"/><c:set var="big" value="2147483648"/><c:set var="dec" value="1.5"/>
<c:set var="bound" value="${1.9}"/><c:set var="flag" value="${true}"/><c:set var="large" value="${4294967297}"/>
<c:catch var="failure"><c:forEach end="2" begin="${bad}" var="i">${i},</c:forEach></c:catch>bad=[${failure}|${failure.cause}]
<c:catch var="failure"><c:forEach end="2" begin="${big}" var="i">${i},</c:forEach></c:catch>big=[${failure}|${failure.cause}]
<c:catch var="failure"><c:forEach end="2" begin="${dec}" var="i">${i},</c:forEach></c:catch>dec=[${failure}|${failure.cause}]
<c:catch var="failure"><c:forEach end="2" begin="${bound}" var="i">${i},</c:forEach></c:catch>bound=[${failure}|${failure.cause}]
<c:catch var="failure"><c:forEach end="2" begin="${flag}" var="i">${i},</c:forEach></c:catch>flag=[${failure}|${failure.cause}]
<c:catch var="failure"><c:forEach end="2" begin="${large}" var="i">${i},</c:forEach></c:catch>large=[${failure}|${failure.cause}]
<c:catch var="failure"><c:forEach end="2" begin="${missing}" var="i">${i},</c:forEach></c:catch>missing=[${failure}|${failure.cause}]
<c:forEach begin="${4294967297}" end="${2.9}" var="k">constant=${k}</c:forEach>
<c:forEach begin="1" end="2" varStatus="loopInfo"><c:catch var="noSuchField">${loopInfo.unknown}</c:catch>caught=${not empty noSuchField}:${loopInfo.count};</c:forEach>
<c:catch var="unusedField"><c:forEach items="${null}" varStatus="loopInfo">${loopInfo.unknown}</c:forEach></c:catch>unused=${empty unusedField}
