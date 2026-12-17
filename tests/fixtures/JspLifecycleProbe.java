import javawc.internal.HttpJspBase;
import jakarta.servlet.ServletConfig;
import jakarta.servlet.ServletContext;
import jakarta.servlet.Servlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.jsp.ErrorData;
import jakarta.servlet.jsp.HttpJspPage;
import jakarta.servlet.jsp.JspPage;
import java.util.Enumeration;

// Supply hook bodies so the order is observable even without scriptlets.
public final class JspLifecycleProbe extends HttpJspBase {
    private static final class Config implements ServletConfig {
        public String getServletName() { return "configured"; }
        public ServletContext getServletContext() { return null; }
        public String getInitParameter(String name) { return null; }
        public Enumeration<String> getInitParameterNames() { return null; }
    }
    private int calls;

    @Override public void jspInit() {
        System.out.println("init=" + getServletConfig().getServletName());
    }
    @Override public void _jspService(HttpServletRequest request, HttpServletResponse response) {
        System.out.println("service=" + ++calls);
    }
    @Override public void jspDestroy() {
        System.out.println("destroy=" + calls);
    }

    private static void printError(ErrorData data, Throwable expected) {
        System.out.println((data.getThrowable() == expected) + ":" + data.getStatusCode() + ":"
                + data.getMethod() + ":" + data.getRequestURI() + ":" + data.getServletName()
                + ":" + data.getQueryString());
    }

    public static void main(String[] args) throws Exception {
        Servlet servlet = new JspLifecycleProbe();
        System.out.println(servlet instanceof JspPage);
        System.out.println(servlet instanceof HttpJspPage);
        servlet.init(new Config());
        HttpJspPage page = (HttpJspPage) servlet;
        page._jspService(null, null);
        page._jspService(null, null);
        servlet.destroy();
        Throwable failure = new IllegalArgumentException("example");
        printError(new ErrorData(failure, 500, "/source", "first"), failure);
        printError(new ErrorData(null, 404, "POST", "/unknown", "second", "id=42"), null);
    }
}
