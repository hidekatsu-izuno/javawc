<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="app" uri="urn:javawc:mapped" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>${app:small(param.b)}|${app:medium(param.s)}|${app:glyph(app:first(param.ch))}|${app:real(param.f)}
${app:small(258)}|${app:medium(65535)}|${app:glyph(app:first(65))}|${app:boxed(param.n)}|${app:decimal(param.d)}
${app:joined(app:pair(param.b,param.s))}|${app:joined(paramValues.item)}|${app:rounding(param.mode)}
<c:catch var="failure">${app:small('128')}</c:catch>${not empty failure}
