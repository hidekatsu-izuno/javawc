<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="fn" uri="jakarta.tags.functions" %><jsp:useBean id="item" class="fixture.PageBeanInputs" scope="request"/>
<c:set target="${item}" property="${param.key}" value="${param.v}"/>
once=${n = 0; item[(n = n+1; param.key)]}:${n}
read=${item[param.key]}|${requestScope.item[param.key]}|${item[param.extra]}
write=${item[param.key] = param.next}|${item[param.key]}|${item[param.history]}
<c:catch var="missing">${item[param.bad]}</c:catch>unknown=${not empty missing}
<c:set var="item" value="${['a','b']}"/>list=${item[param.pos]}
<c:set var="item" value="${fn:split('red,blue',',')}"/>array=${item[param.pos]}
<c:set var="item" value="${{1:'number','1':'string'}}"/>map=${item[param.pos]}:${item[1]}
