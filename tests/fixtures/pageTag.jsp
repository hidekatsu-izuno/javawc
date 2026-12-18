<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="app" uri="urn:javawc:mapped" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:set var="seed" value="first"/><app:greet text="${param.q}" number="${app:units(param.q)}"/>|${result}|${requestScope.trace}|${empty seed}
<app:greet text="again"/>|${result}
