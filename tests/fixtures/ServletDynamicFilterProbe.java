import java.io.IOException;
import java.util.Set;
import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public class ServletDynamicFilterProbe extends HttpServlet {
    static String report;
    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> classes, ServletContext context) {
            var instance = context.addFilter("instance", new Supplied("kept"));
            var type = context.addFilter("type", Trace.class);
            var named = context.addFilter("named", "ServletDynamicFilterProbe$Trace");
            if (context.addFilter("declared", Trace.class) != null) throw new AssertionError();
            instance.setInitParameter("tag", "first");
            type.setInitParameter("tag", "middle");
            named.setInitParameter("tag", "last");
            instance.addMappingForUrlPatterns(null, false, "/filtered/*");
            type.addMappingForUrlPatterns(null, true, "/filtered/*");
            type.addMappingForServletNames(null, true, "endpoint");
            named.addMappingForServletNames(null, false, "endpoint");
            report = (context.addFilter("type", Trace.class) == null) + " "
                + (context.getFilterRegistration("named").getClassName().equals(Trace.class.getName())) + " "
                + context.getFilterRegistrations().size();
            try { context.addFilter("", Trace.class); }
            catch (IllegalArgumentException expected) { report += " rejected"; }
        }
    }

    public static class Trace implements Filter {
        String state = "new";
        String label;
        int count;
        @PostConstruct private void setup() { state += "+"; }
        public void init(FilterConfig config) {
            label = config.getFilterName() + ":" + config.getInitParameter("tag") + ":" + state;
        }
        public void doFilter(ServletRequest req, ServletResponse res, FilterChain chain)
                throws IOException, ServletException {
            res.getWriter().print(label + ":" + ++count + " ");
            chain.doFilter(req, res);
        }
        public void destroy() { System.out.println("filter-destroy " + label); }
        @PreDestroy private void cleanup() { System.out.println("filter-release " + label); }
    }
    public static class Supplied extends Trace {
        public Supplied(String state) { this.state = state; }
    }
    protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().print(report);
        try { getServletContext().addFilter("late", Trace.class); }
        catch (IllegalStateException expected) { res.getWriter().println(" closed"); }
    }
}
