<%@ page contentType="text/plain;charset=UTF-8" session="false" %>dest=${pageContext.request.dispatcherType}|${pageContext.request.queryString}|${requestScope['jakarta.servlet.include.query_string']}
x=${param.x}|${paramValues.x[0]}|${paramValues.x[1]}|${paramValues.x[2]}|${paramValues.x[3]}|${paramValues.x[4]}
other=${param['a b']}|${param['empty'] == ''}|${param.missing == null}|${param.symbols}
