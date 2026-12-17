<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="sql" uri="jakarta.tags.sql" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<sql:setDataSource dataSource="${db}" scope="request"/>
<sql:update var="count" sql="update items set title=? where id=?"><sql:param value="${param.value}"/><sql:param> 42 </sql:param></sql:update>
count=${count}
<c:catch var="failed"><sql:update var="other" scope="request" dataSource="${db}">delete from items where id=? and created = ? and day=?<sql:param/><sql:dateParam value="${stamp}"/><sql:dateParam type="date" value="${stamp}"/></sql:update></c:catch>
other=${other},failed=${not empty failed}
${record.trace}
