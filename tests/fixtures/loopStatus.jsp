<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %>
<c:forEach begin="1" end="6" step="2" varStatus="row">
<c:if test="${row.first}"><c:set var="saved" value="${row}"/><c:set target="${settings}" property="observedRow" value="${row}"/></c:if>
[${settings.rowSummary}|${saved == row}:${saved.current}:${saved.index}:${saved.count}:${saved.first}:${saved.last}:${saved.begin}:${saved.end}:${saved.step}:${saved[param.field]}]
</c:forEach>
done=${empty pageScope.row}:${settings.rowSummary}
<c:forTokens items="X,Y,Z" delims="," varStatus="token"><c:set var="alias" value="${pageScope.token}"/>${alias.current}:${empty alias.begin}:${empty alias.end}:${empty alias.step};</c:forTokens>
<c:set var="reused" value="prior"/><c:forEach begin="3" end="2" varStatus="reused">unreachable</c:forEach>empty=${empty pageScope.reused}
<c:catch var="bad"><c:forEach begin="1" end="3" var="item" varStatus="broken"><c:set var="before" value="${broken}"/>${fn:substring('abc','bad',1)}</c:forEach></c:catch>
caught=${not empty bad}:${empty pageScope.item}:${empty pageScope.broken}:${before.count}
<c:import url="/importTarget.jsp" varReader="source"><c:set target="${settings}" property="importSource" value="${source}"/>char=${settings.importChar}</c:import>closed=${settings.importClosed}:${empty source}
