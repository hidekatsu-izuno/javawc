<%@ page contentType="text/plain;charset=UTF-8" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %>pageInitial=${fn:length(pageScope)}:${pageScope['jakarta.servlet.jsp.jspPageContext'] == pageContext}:${pageScope['jakarta.servlet.jsp.jspRequest'] == pageContext.request}:${pageScope['jakarta.servlet.jsp.jspSession'] != null}:${pageScope['jakarta.servlet.jsp.jspConfig'] != null}
<c:set var="savedPage" value="${pageScope}"/><c:set var="nameKey" value="createdByMap"/><c:set target="${savedPage}" property="${nameKey}" value="alpha"/>dynamic=${createdByMap}:${pageScope[nameKey]}:${savedPage.createdByMap}:${true ? pageScope[nameKey] : 'missing'}
<c:set var="createdByMap" value="beta"/>updated=${savedPage[nameKey]}<c:remove var="createdByMap" scope="page"/>removed=${savedPage[nameKey] == null}
<c:set var="shadow" scope="request" value="lower"/><c:set target="${pageScope}" property="shadow" value="upper"/>shadow=${shadow}<c:remove var="shadow" scope="page"/>:${shadow}<c:set target="${savedPage}" property="shadow" value="again"/><c:set target="${savedPage}" property="shadow" value="${null}"/>:${shadow}
<c:set var="hit" value="${0}"/><c:forEach items="${savedPage}" var="binding"><c:if test="${binding.key == 'nameKey'}"><c:set var="hit" value="${hit+1}"/>key=${binding.value}</c:if></c:forEach>hits=${hit}:${empty savedPage.binding}
<c:catch var="caught"><c:forEach var="index" begin="1" end="2">${savedPage.index}${1%0}</c:forEach></c:catch>caught=${not empty savedPage.caught}:${empty savedPage.index}
<c:set var="shade" scope="application" value="A"/><c:set var="shade" scope="session" value="S"/><c:set var="shade" scope="request" value="R"/><c:if test="${not empty param.x}"><c:set var="shade" value="${param.x}"/></c:if>
<c:out value="${shade}"/>|${pageScope.shade}|${requestScope.shade}|${sessionScope.shade}|${applicationScope.shade}
<c:remove var="shade" scope="page"/>${shade}<c:remove var="shade" scope="request"/>${shade}<c:set var="shade" scope="session" value="${null}"/>${shade}
<c:set var="shade" scope="page">  abc  </c:set>${shade}<c:set var="shade" value="${param.missing}"/>${shade == null}|${empty applicationScope.shade}
<c:set var="items" value="${paramValues.x}"/>${fn:length(items)}<c:if test="${not empty items}">|${fn:join(pageScope.items, ',')}</c:if>
<c:set var="shade" value="p"/><c:set var="shade" value="r" scope="request"/><c:set var="shade" value="s" scope="session"/><c:set var="shade" value="a" scope="application"/><c:remove var="shade"/>${empty shade}
<c:set var="body">  ${param.x} : ${param.y}  </c:set>[<c:out value="${body}"/>]<c:set var="body">${param.y}</c:set>[${body == null}]
<c:if test="${not empty param.x}" var="found" scope="request">hit=${requestScope.found}</c:if>|${found}
<c:if test="${empty param.x}" var="missing"/>|${pageScope.missing}
<c:set var="view" value="${requestScope}"/><c:set var="before" value="${fn:length(view)}"/>
<c:set var="probe" scope="request" value="created"/>request=${view.probe}:${fn:length(view) == before+1}
<c:set target="${view}" property="probe" value="${17}"/>updated=${requestScope.probe}:${view.probe == 17}
<c:set var="seen" value="${0}"/><c:forEach var="pair" items="${view}"><c:if test="${pair.key == 'probe'}"><c:set var="seen" value="${seen+1}"/>item=${pair.value}</c:if></c:forEach>seen=${seen}
<c:set target="${requestScope}" property="probe" value="${null}"/>removed=${view.probe == null}:${fn:length(view) == before}
<c:set target="${view}" property="probe" value="again"/><c:remove scope="request" var="probe"/>cleared=${view.probe == null}
<c:set var="view" value="${sessionScope}"/><c:set var="before" value="${fn:length(view)}"/>
<c:set var="probe" scope="session" value="created"/>session=${view.probe}:${fn:length(view) == before+1}
<c:set target="${view}" property="probe" value="${17}"/>updated=${sessionScope.probe}:${view.probe == 17}
<c:set var="seen" value="${0}"/><c:forEach var="pair" items="${view}"><c:if test="${pair.key == 'probe'}"><c:set var="seen" value="${seen+1}"/>item=${pair.value}</c:if></c:forEach>seen=${seen}
<c:set target="${sessionScope}" property="probe" value="${null}"/>removed=${view.probe == null}:${fn:length(view) == before}
<c:set target="${view}" property="probe" value="again"/><c:remove scope="session" var="probe"/>cleared=${view.probe == null}
<c:set var="view" value="${applicationScope}"/><c:set var="before" value="${fn:length(view)}"/>
<c:set var="probe" scope="application" value="created"/>application=${view.probe}:${fn:length(view) == before+1}
<c:set target="${view}" property="probe" value="${17}"/>updated=${applicationScope.probe}:${view.probe == 17}
<c:set var="seen" value="${0}"/><c:forEach var="pair" items="${view}"><c:if test="${pair.key == 'probe'}"><c:set var="seen" value="${seen+1}"/>item=${pair.value}</c:if></c:forEach>seen=${seen}
<c:set target="${applicationScope}" property="probe" value="${null}"/>removed=${view.probe == null}:${fn:length(view) == before}
<c:set target="${view}" property="probe" value="again"/><c:remove scope="application" var="probe"/>cleared=${view.probe == null}
request=${pageContext.request.scheme}:${pageContext.request.protocol}:${pageContext.request.secure}:${pageContext.request.contentLength}:${pageContext.request.contentLengthLong}:${pageContext.request.remoteUser == null}:${pageContext.request.asyncStarted}
parameters=${fn:length(pageContext.request.parameterMap)}:${pageContext.request.parameterMap.x[0]}:${pageContext.request['method']}:${pageContext.request.serverPort > 0}
response=${pageContext.response.status+1}:${pageContext.response.committed}:${pageContext.response.characterEncoding}:${pageContext.request.secure ? 0 : pageContext.response.status}:${pageContext.response.status == 200 and not pageContext.response.committed}
session=${not empty pageContext.session.id}:${pageContext.session.creationTime > 0}:${pageContext.session['new']}:${pageContext.session.servletContext == pageContext.servletContext}
config=${pageContext.servletContext.contextPath}:${pageContext.servletContext.majorVersion}:${pageContext.servletContext.minorVersion}:${pageContext.servletContext.effectiveMajorVersion}:${pageContext.servletConfig.servletContext == pageContext.request.servletContext}
<c:set var="req" value="${pageContext.request}"/><c:set var="res" value="${pageContext.response}"/><c:set var="sess" value="${pageContext.session}"/><c:set var="cfg" value="${pageContext.servletConfig}"/><c:set var="ctx" value="${pageContext.servletContext}"/>aliases=${req.method}:${req.contentLengthLong}:${req.secure}:${res.status}:${res.committed}:${sess.id == pageContext.session.id}:${cfg.servletContext == ctx}:${ctx.majorVersion}:${req.servletContext.contextPath}
