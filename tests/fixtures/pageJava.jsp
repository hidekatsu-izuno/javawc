<%@ page contentType="text/plain;charset=UTF-8" session="false" import="fixture.PageFunctions" %><%!
    private int initial;
    public void jspInit() { initial = 40; System.err.println("jwc-page-hook init"); }
    public void jspDestroy() { initial = 0; System.err.println("jwc-page-hook destroy"); }
    private int step(int input) { return initial + input; }
%><% System.err.println("jwc-page-hook service"); String key = request.getParameter("q"); pageContext.setAttribute("label", key); for (int i=0; i<2; i++) { %>item"<%= step(i) %>"<% } %>|<%= PageFunctions.mark(key, initial) %>|${label}|<%= application == config.getServletContext() %>
