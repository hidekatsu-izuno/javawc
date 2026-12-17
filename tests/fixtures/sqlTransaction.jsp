<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="sql" uri="jakarta.tags.sql" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<sql:transaction dataSource="${db}" isolation="serializable">
<sql:update var="count" sql="update t set a=1"/>
<sql:update var="count2" sql="update t set a=2"/>
</sql:transaction>
updated=${count}:${count2}
<c:catch var="failure"><sql:transaction dataSource="${db}"><sql:update sql="fail"/></sql:transaction></c:catch>
failed=${not empty failure}:${failure.message}:${failure.cause.message}
<sql:transaction dataSource="${db}" isolation="${param.level}"><sql:update sql="dynamic"/></sql:transaction>
<c:catch var="invalid"><sql:transaction dataSource="${db}" isolation="${param.level}x"><sql:update sql="unexpected"/></sql:transaction></c:catch>
<c:catch var="bounds"><sql:query dataSource="${db}" var="bad" startRow="-1" sql="unexpected"/></c:catch>
<c:catch var="emptySql"><sql:update dataSource="${db}" sql="  "/></c:catch>
invalid=${not empty invalid}:${not empty bounds}:${not empty emptySql}
${record.trace}
<c:catch var="noDb"><sql:update dataSource="${unavailable}" sql="unreachable"/></c:catch>
<c:catch var="noTx"><sql:transaction dataSource="${unavailable}"><sql:update sql="unreachable"/></sql:transaction></c:catch>
<c:catch var="noCommit"><sql:transaction dataSource="${interrupted}" isolation="read_committed"><sql:update sql="pending"/></sql:transaction></c:catch>
error=${noDb.message}
causes=${noDb.cause.message}:${noTx.cause.message}:${noCommit.cause.message}
${interruptedRecord.trace}
