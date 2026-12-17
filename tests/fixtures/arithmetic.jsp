<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %><c:set var="n" value="${7}"/>
precedence=${1+2*3}|${(1+2)*3}|${10-5-3}|${1.5e-2+1.25E+1}|${2*-3}|${'x' += 1+2}|${1+2 == 3 ? 4+5 : 1%0}
integer=${n+3}|${n-10}|${n*3}|${n div 2}|${n%2}|${-n}|${n*-2}|${n--2}|${n mod 4 + 1}
long=${9223372036854775807+1}|${9223372036854775807+n}|${(-9223372036854775807-1) % -1}
decimal=${n+0.5}|${'1e2'-n}|${n*'0.25'}|${'9.25'%n}|${-(n / 2)}|${-0.0}|${'1E2' div 2}
missing=${null+null}|${null / null}|${null mod null}|${null*2}|${''+n}|${null-3}|${-param.absent}
zero=${1/0}|${0/0}|${n/0}|${n%0.0}|${null div 0}
<c:catch var="zero">a${1%0}b</c:catch>zeroError=${not empty zero}
<c:catch var="bad">input=${param.x + 1}|${param.x - n}|${param.x * n}|${param.x div n}|${param.x mod n}|${-param.x}</c:catch>caught=${not empty bad}
<c:set var="size" value="${fn:length('abc')+1}"/><c:forEach var="i" begin="1" end="${size - 1}" varStatus="s"><c:if test="${s.count mod 2 eq 1}">[${i*n}:${fn:substring('abcd',s.index-1,s.index)}]</c:if></c:forEach>
folded=${'k' += 1+2 += true += null += '日本語'}|${'😀' += '💻'}|${'a' += 1.0}
concat=${'a' += param.x += '-' += n+2}|${param['a-b'] += '/*+-%'}
constants=${'42'+8}|${'1e2'-'2'}|${'2.5'*2}|${'17' mod '5'}|${null-3}|${''+2}|${'-0' div 2}|${'3'+null}|${'9223372036854775807'+1}
<c:catch var="invalid">${'x'+1}</c:catch>badConstant=${not empty invalid}
