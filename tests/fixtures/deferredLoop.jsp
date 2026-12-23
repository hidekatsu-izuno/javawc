<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>escaped=\#{param.q}:${param.q}
values=<c:forEach items="#{paramValues.q}" varStatus="s">[${s.index}:${s.current}]</c:forEach>
tokens=<c:forTokens items="#{param.q}" delims="," varStatus="t">[${t.count}:${t.current}]</c:forTokens>
<c:set var="row" value="prior"/>
rows=<c:forEach items="#{paramValues.q}" var="row" varStatus="s">[${row}:${pageScope.row}:${s.current}]</c:forEach>after=${row}
words=<c:forTokens items="#{param.q}" delims="," var="word">[${word}:${pageScope.word}]</c:forTokens>
write=${requestScope.rows = ['one','two']; ''}<c:forEach items="#{requestScope['rows']}" var="row">[${row}:${row = 'updated'}:${row}]</c:forEach>:${requestScope.rows[0]}:${requestScope.rows[1]}
nested=<c:forEach items="#{paramValues.q}" var="outer">[${outer}<c:forTokens items="#{param.q}" delims="," var="outer">(${outer})</c:forTokens>:${outer}]</c:forEach>
<c:catch var="failure"><c:forEach items="#{requestScope.rows}" var="row">${1%0}</c:forEach></c:catch>restored=${not empty failure}:${empty row}
