<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="sql" uri="http://java.sun.com/jsp/jstl/sql" %>
<sql:query var="data" dataSource="${db}" startRow="${1.9}" maxRows="${4294967297}">select id, label from items where id &gt; ?<sql:param value="${param.id}"/></sql:query>
${data.rowCount}:${data.limitedByMaxRows}:${data.columnNames[1]}:${data.rows[0].id}:${data.rowsByIndex[0][1]}
<sql:query var="all" dataSource="${db}" scope="request" sql="select id, label from items"/>
${all.rowCount}:${all.limitedByMaxRows}:${all.rows[2].LABEL}:${all.rowsByIndex[0][0]}
${record.trace}
