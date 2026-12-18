import jakarta.el.ELContext;
import jakarta.servlet.*;
import jakarta.servlet.http.HttpSession;
import jakarta.servlet.jsp.*;
import java.io.PrintWriter;
import java.util.Enumeration;

// Probe PageContext's concrete methods on an application-defined context.
final class ServletPageContext extends PageContext {
    private ServletRequest request;
    private int reads;

    static void check(ServletRequest req, PrintWriter out) {
        ServletPageContext context = new ServletPageContext();
        // The container also reads error attributes after service returns.
        // Only the PageContext under test should see this simulated failure.
        java.util.Map<String, Object> attributes = new java.util.HashMap<>();
        context.request = new ServletRequestWrapper(req) {
            public Object getAttribute(String key) { return attributes.get(key); }
        };
        out.println(context.pushBody() == null && context.pushBody(out) == null && context.popBody() == null);
        out.println(context.getErrorData().getStatusCode());
        context.reads = 0;
        Exception error = new Exception("example");
        attributes.put("jakarta.servlet.error.status_code", 503);
        attributes.put("jakarta.servlet.error.exception", error);
        attributes.put("jakarta.servlet.error.request_uri", "/sample");
        attributes.put("jakarta.servlet.error.method", "PATCH");
        attributes.put("jakarta.servlet.error.servlet_name", "sample");
        attributes.put("jakarta.servlet.error.query_string", "x=1");
        ErrorData data = context.getErrorData();
        out.println(context.reads + ":" + data.getStatusCode() + ":" + (data.getThrowable() == error));
        out.println(data.getRequestURI() + ":" + data.getMethod() + ":" + data.getServletName() + ":" + data.getQueryString());
        attributes.put("jakarta.servlet.error.status_code", "invalid");
        try {
            context.getErrorData();
            out.println("accepted invalid status");
        } catch (ClassCastException expected) {
            out.println("wrong type:" + context.reads);
        }
    }

    public ServletRequest getRequest() { reads++; return request; }
    public void initialize(Servlet s, ServletRequest q, ServletResponse r, String e, boolean session, int size, boolean auto) {}
    public void release() {}
    public HttpSession getSession() { return null; }
    public Object getPage() { return null; }
    public ServletResponse getResponse() { return null; }
    public Exception getException() { return null; }
    public ServletConfig getServletConfig() { return null; }
    public ServletContext getServletContext() { return null; }
    public void forward(String path) {}
    public void include(String path) {}
    public void include(String path, boolean flush) {}
    public void handlePageException(Exception e) {}
    public void handlePageException(Throwable e) {}
    public void setAttribute(String name, Object value) {}
    public void setAttribute(String name, Object value, int scope) {}
    public Object getAttribute(String name) { return null; }
    public Object getAttribute(String name, int scope) { return null; }
    public Object findAttribute(String name) { return null; }
    public void removeAttribute(String name) {}
    public void removeAttribute(String name, int scope) {}
    public int getAttributesScope(String name) { return 0; }
    public Enumeration<String> getAttributeNamesInScope(int scope) { return null; }
    public JspWriter getOut() { return null; }
    public ELContext getELContext() { return null; }
}
