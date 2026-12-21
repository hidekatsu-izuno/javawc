<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>start<% String action = request.getParameter("action"); int count = 0;
for (int i = 0; i < 2; i++) {
    pageContext.setAttribute("step", i);
    if ("direct".equals(action)) { %>discard<jsp:forward page="/WEB-INF/writerChild.jsp"/>unreachable<% }
%><c:if test="${step == 1}"><c:if test="${param.action == 'forward'}"><jsp:forward page="/WEB-INF/view.jsp"><jsp:param name="name" value="${param.q}"/></jsp:forward></c:if><c:if test="${param.action == 'redirect'}"><c:redirect url="/next?prior=v"><c:param name="from" value="${param.q}"/></c:redirect></c:if></c:if>[<%= i %>]<% count++; } %>|<%= count %>|end
