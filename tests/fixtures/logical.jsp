<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %><c:set var="label" value="edge"/>
constant=${true ? 'yes' : 1%0}|${false && 1%0}|${true || 1%0}|${null ? 'bad' : label}|${'TrUe' ? param.x : 'bad'}
logic=${param.flag || not empty param.x and param.x ne 'skip'}|${(param.flag or not empty param.x) && param.x != 'skip'}|${!(param.flag or empty param.x)}
select=${param.flag ? fn:toUpperCase(param.x) : empty param.x ? '?:' : fn:trim(param.x)}
nested=${param.flag ? (empty param.x ? 'none' : param.x) : 'off'}|${fn:replace('a-b','-',param.flag ? label : ':')}
null=<c:out value="${param.flag ? null : param.x}" default="missing"/>|${fn:length(param.flag ? paramValues.x : 'abc')}
loop=<c:forEach var="n" varStatus="s" begin="1" end="3">${s.first || s.last ? (s.first ? label : s.current) : n}</c:forEach>
<c:catch var="failure">short=${param.flag and fn:contains(fn:substring('abcdef',param.start,3),'a')}|${!param.flag || fn:contains(fn:substring('abcdef',param.start,3),'b')}|${param.flag ? fn:substring('abcdef',param.start,3) : 'skipped'}</c:catch>caught=${not empty failure}
