import java.io.IOException;
import java.util.Set;
import jakarta.servlet.ServletContainerInitializer;
import jakarta.servlet.ServletContext;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

// A deployment-provided JSP handler exposes the configuration it receives.
public class ServletJspFileProbe extends HttpServlet {
    static String report = "";
    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> types, ServletContext context) {
            try { context.addJspFile("relative", "page.jsp"); }
            catch (IllegalArgumentException expected) { report += "relative "; }
            try { context.addJspFile("missing", null); }
            catch (IllegalArgumentException expected) { report += "missing "; }
            var page = context.addJspFile("page", "/WEB-INF/page.jsp");
            page.addMapping("/page");
            page.setLoadOnStartup(1);
            report += page.getClassName() + " "
                + (context.addJspFile("page", "/other.jsp") == null) + " "
                + page.setInitParameter("jspFile", "/changed.jsp") + " "
                + page.setInitParameter("extra", "local");
            context.addJspFile("second", "/another.jsp").addMapping("/second");
        }
    }
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var out = response.getWriter();
        out.println(report);
        out.println(getServletName() + " " + getInitParameter("jspFile") + " "
            + getInitParameter("shared") + " " + getInitParameter("extra"));
        try { getServletContext().addJspFile("late", "/late.jsp"); }
        catch (IllegalStateException expected) { out.println("closed"); }
    }
}
