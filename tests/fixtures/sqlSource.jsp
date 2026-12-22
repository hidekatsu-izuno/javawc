<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="sql" uri="jakarta.tags.sql" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:catch var="wrongType"><sql:update dataSource="jdbc:fixture:shadow" sql="unexpected"/></c:catch>
<c:set target="${settings}" property="problem" value="${wrongType}"/>
type=${settings.failureType}
<c:if test="${param.sql eq 'source'}">
<sql:setDataSource url="jdbc:fixture:direct" driver="ServletPageObjects$FixtureDriver" user="${param.user}" password="sample" var="direct" scope="request"/><sql:update dataSource="${direct}" sql="direct" var="a"/>
<sql:setDataSource url="jdbc:fixture:registered" driver="ServletPageObjects$FixtureDriver" user="registered"/><sql:update sql="fallback" var="b"/>
<sql:setDataSource url="jdbc:fixture:anonymous"/><sql:update sql="anonymous" var="c"/>
<sql:setDataSource dataSource="jdbc:fixture:direct, ServletPageObjects$FixtureDriver, user+1, sample" var="configured"/><sql:update dataSource="${configured}" sql="configured" var="d"/>
<sql:update dataSource="jdbc:fixture:anonymous" sql="literal" var="e"/>
<sql:setDataSource dataSource="jdbc/orders" var="named"/>
<sql:update dataSource="${named}" sql="named" var="f"/>
<sql:transaction dataSource="jdbc/orders"><sql:update sql="transaction" var="g"/></sql:transaction>
named=${f},${g}
<c:set var="binding" value="previous"/>
<c:catch var="nullFailure"><sql:setDataSource dataSource="jdbc/null" var="binding"/></c:catch>
binding=${empty binding}:${empty nullFailure}
<c:catch var="missing"><sql:setDataSource url="jdbc:fixture:none" driver="fixture.MissingDriver"/></c:catch>
<c:catch var="malformed"><sql:setDataSource dataSource="a,b,c,d,e"/></c:catch>
${a},${b},${c},${d},${e}:${not empty missing}:${not empty malformed}
</c:if>
