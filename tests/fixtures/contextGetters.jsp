<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><c:set var="ctx" value="${pageContext.servletContext}"/><c:set var="cfg" value="${ctx.sessionCookieConfig}"/>cookie=${pageContext.servletContext.sessionCookieConfig.name}:${cfg.path}:${cfg.domain}:${cfg.httpOnly}:${cfg.secure}:${cfg.maxAge}
dynamic=${pageContext.servletContext[param.config][param.key]}:${cfg[param.key]}
tracking=${not empty ctx.defaultSessionTrackingModes}:${not empty ctx.effectiveSessionTrackingModes}
jsp=${not empty pageContext.servletContext.jspConfigDescriptor.jspPropertyGroups}:${empty ctx.jspConfigDescriptor.taglibs}
registration=${not empty ctx.servletRegistrations['bean-attributes']}:${empty ctx.filterRegistrations['absent']}:${ctx.classLoader != null}
request=${pageContext.request.pathTranslated == null}:${pageContext.request.reader != null}
response=${pageContext.response.trailerFields == null}:${pageContext.response.writer != null}
<c:catch var="readConflict">${pageContext.request.inputStream != null}</c:catch><c:catch var="writeConflict">${pageContext.response.outputStream != null}</c:catch>streams=${not empty readConflict}:${not empty writeConflict}
<c:catch var="noAsync">${pageContext.request.asyncContext != null}</c:catch><c:catch var="noMultipart">${pageContext.request.parts != null}</c:catch>unavailable=${not empty noAsync}:${not empty noMultipart}
