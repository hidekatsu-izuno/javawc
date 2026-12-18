<%@ page contentType="text/plain;charset=UTF-8" %><%@ taglib prefix="fmt" uri="jakarta.tags.fmt" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
<fmt:setLocale value="${param.lang}"/>
plain=<fmt:formatNumber value="${12345.625}" minFractionDigits="3"/>
percent=<fmt:formatNumber type="percent" value="0.255" maxFractionDigits="1"/>
money=<fmt:formatNumber type="currency" value="1234.5" currencyCode="USD"/>
symbol=<fmt:formatNumber type="currency" value="10" currencySymbol="credits"/>
pattern=<fmt:formatNumber pattern="#,##0.00">  -1203.5  </fmt:formatNumber>
<fmt:formatNumber var="s" scope="request" value="23" groupingUsed="false" minIntegerDigits="5"/>
saved=${requestScope.s}
<fmt:parseNumber var="n" parseLocale="en-US" value="1,234.5"/>
number=${n}|<fmt:formatNumber value="${n}" groupingUsed="false" minFractionDigits="2"/>
<fmt:parseNumber var="ratio" parseLocale="en_US" type="percent"> 25% </fmt:parseNumber>ratio=${ratio}
<fmt:parseNumber integerOnly="true" parseLocale="en_US" value="123.45" var="integer"/>integer=${integer+1}
<fmt:parseNumber var="s" scope="request" value=""/>removed=${empty requestScope.s}
<c:catch var="bad"><fmt:parseNumber value="${param.input}" var="input"/></c:catch>input=${not empty bad}:${not empty bad.cause}:${bad.message}:${input}
<c:catch var="badType"><fmt:formatNumber value="12.25" type="${param.kind}"/></c:catch>badType=${not empty badType}:${badType.message}
<c:catch var="parseType"><fmt:parseNumber value="123" type="${param.kind}" var="n"/></c:catch>type=${parseType.message}
<c:catch var="invalid"><fmt:formatNumber value="bad value" var="n"/></c:catch>invalid=${invalid.message}:${not empty invalid.cause}
<c:set var="digits" value="${2.9}"/>digits=<fmt:formatNumber value="1" minFractionDigits="${digits}"/>
