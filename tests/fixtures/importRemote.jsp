<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>
<c:catch var="failure"><c:import url="http://127.0.0.1:${param.port}/${param.mode}" charEncoding="${param.encoding}" var="payload"><c:param name="q" value="a b"/></c:import></c:catch>
${not empty failure}:${f:length(payload)}:[${f:substring(payload,0,12)}]
