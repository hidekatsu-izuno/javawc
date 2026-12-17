<%@ page contentType="text/plain;charset=UTF-8" session="false" isErrorPage="true" %>type=${pageContext.request.dispatcherType}:${pageContext.response.status}:${pageContext.request.requestURI}
attributes=${requestScope['jakarta.servlet.error.status_code']}:${requestScope['jakarta.servlet.error.request_uri']}:${empty requestScope['jakarta.servlet.error.servlet_name']}
exception=${pageContext.exception == requestScope['jakarta.servlet.jsp.jspException']}:${pageContext.exception == requestScope['jakarta.servlet.error.exception']}:${empty pageContext.exception}
details=${pageContext.errorData.method}:${pageContext.errorData.queryString}:${requestScope['jakarta.servlet.error.method']}:${requestScope['jakarta.servlet.error.query_string']}
errors=${pageContext.errorData.statusCode}:${pageContext.errorData.requestURI}:${pageContext.errorData.servletName == requestScope['jakarta.servlet.error.servlet_name']}:${pageContext.errorData.throwable == pageContext.exception}
