<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %><c:set var="ten" value="${10}"/>
strings=${'10' < '2'}|${'z' ge 'a'}|${'abc' le 'abc'}|${'0' ne ''}|${'a<b' eq 'a<b'}
constant=${'😀' lt ''}|${'😀' gt 'a'}|${true ne false}|${1 + 2 eq 3 ? 'ok' : 1%0}|${null ne 'x'}|${null lt 'x'}
numbers=${ten > 2}|${ten lt '02'}|${'010' == ten}|${-3 <= -2}|${9223372036854775807 gt 9223372036854775806}|${'' == 0}
float=${1.75 > 1}|${'1.2' lt 1.25}|${2.5e1 == 25}|${-0.75 >= -1}|${1.5}|${'' eq 0.0}
boolean=${(empty param.x) eq true}|${(empty param.x) == 'TRUE'}|${true eq 'True'}
null=${null <= null}|${null >= null}|${null < null}|${null > null}|${null le ''}|${null eq 0}|${null == false}
functions=${fn:length('0123456789') > 2}|${fn:indexOf('abcdef','c') == 2}|${fn:contains('test','e') eq true}|${param.flag == true}|${param.flag ne false}
loop=<c:forEach var="n" varStatus="s" begin="9" end="11"><c:if test="${s.index ge ten and s.count lt 3}">[${n}]</c:if>${s.count == 2 ? 'middle' : n}|${s.first == (n == 9)};</c:forEach>
<c:catch var="bad">input=${param.x lt ten}|${param.x ge ten}|${param.x eq 10}|${param.x gt '2'}|${param.x > 2 == true and not empty param.x}</c:catch>caught=${not empty bad}
<c:catch var="skipped">strict=${param.missing lt fn:substring('abc',param.start,1)}</c:catch>caught=${not empty skipped}
coercion=${'010' == 10}|${2 gt '01'}|${'4.5' lt 5.0}|${true eq 'TRUE'}|${'no' ne false}|${-0.0 lt 0.0}|${0/0 eq 0/0}|${0/0 gt 1/0}
<c:catch var="invalid">${'1.5' eq 1}</c:catch>badConversion=${not empty invalid}
