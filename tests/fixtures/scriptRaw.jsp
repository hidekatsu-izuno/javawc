<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="t" uri="urn:javawc:script-raw" %>
<t:run mode="direct">  ${param.q} <%= 2+3 %> <%-- hidden --%> <jsp:include page="oops"/> </t:run>
<t:run mode="direct">${param.q}<item key="${param.q}"/></t:run>
<t:run><jsp:attribute name="mode">repeat</jsp:attribute><jsp:body> ${param.q} <%= 4 %> </jsp:body></t:run>
<%@ taglib prefix="f" tagdir="/WEB-INF/tags" %>
<f:verbatim>  ${param.q} <%= 2+3 %> <%-- hidden --%> <jsp:include page="oops"/> </f:verbatim>
<f:verbatim><jsp:body>  ${param.q} <%= 4 %> </jsp:body></f:verbatim>
