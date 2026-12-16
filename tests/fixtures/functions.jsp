<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>${f:length(param.x)}|${f:trim(param.x)}|${f:toUpperCase(param.x)}|${f:toLowerCase(param.x)}
${f:contains(param.x, 'abc')}|${f:containsIgnoreCase(param.x, 'aBc')}|${f:startsWith(param.x, 'a')}|${f:endsWith(param.x, 'b')}|${f:indexOf(param.x, 'b')}
${f:substringBefore(param.x, ',')}|${f:substringAfter(param.x, ',')}|${f:substringAfter(param.x, '')}|${f:substringBefore(param.x, '')}
${f:substring(param.x, -1, 999)}|${f:substring(param.x, 4, 2)}|${f:substring(param.x, 99, -1)}|${f:substring(param.x, param.start, -1)}
${f:replace(param.x, ',', '(,)')}|${f:replace(param.x, '', 'x')}|${f:escapeXml(f:trim(param.x))}
${f:join(f:split(param.x, ',;'), '|')}|${f:length(f:split(param.x, ',;'))}|${f:join(f:split(param.x, ''), ',')}
<c:out value="${f:toLowerCase(f:trim(param.x))}"/>|${f:replace('x,y', ',', param['a,b'])}|${f:substring('abcd', 1, f:indexOf('abc', 'c'))}
