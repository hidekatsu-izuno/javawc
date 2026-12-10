import java.io.IOException;
import java.io.PrintWriter;
import java.util.Collection;
import java.util.Map;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.FilterConfig;
import jakarta.servlet.FilterRegistration;
import jakarta.servlet.Registration;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRegistration;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebInitParam;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public class ServletRegistrationProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        ServletContext context = getServletContext();
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        out.println(context.getAttribute("startup-registrations"));
        out.println(context.getAttribute("filter-registrations"));
        Map<String, ? extends ServletRegistration> servlets = context.getServletRegistrations();
        Map<String, ? extends FilterRegistration> filters = context.getFilterRegistrations();
        out.println(servlets.size() + ":" + filters.size());
        ServletRegistration servlet = context.getServletRegistration("report");
        FilterRegistration filter = filters.get("audit");
        printRegistration(servlet, out);
        printRegistration(filter, out);
        Collection<String> mappings = servlet.getMappings();
        out.println(mappings.size() + ":" + mappings.contains("/probe/*") + ":"
                + mappings.contains("/inspect") + ":" + servlet.getRunAsRole());
        out.println(filter.getUrlPatternMappings().contains("/probe/*") + ":"
                + filter.getServletNameMappings().contains("annotations") + ":"
                + filter.getServletNameMappings().contains("report"));
        out.println(filters.get("global").getServletNameMappings().size());
        ServletRegistration annotated = servlets.get("annotations");
        out.println(annotated.getName() + ":" + annotated.getInitParameter("mode") + ":"
                + annotated.getMappings().contains("/annotation-alt") + ":" + annotated.getRunAsRole());
        out.println(filters.get("ann-filter").getInitParameter("mode") + ":"
                + filters.get("ann-filter").getUrlPatternMappings().contains("/annotation"));
        out.println(servlets.get("unmapped").getMappings().isEmpty() + ":"
                + (context.getServletRegistration("unknown") == null) + ":"
                + (context.getFilterRegistration("unknown") == null));
        mappings.add("/local");
        servlets.clear();
        filters.clear();
        out.println(mappings.contains("/local") + ":" + servlet.getMappings().contains("/local") + ":"
                + context.getServletRegistrations().size() + ":" + context.getFilterRegistrations().size());
    }

    private static void printRegistration(Registration registration, PrintWriter out) {
        Map<String, String> params = registration.getInitParameters();
        boolean locked;
        try {
            params.put("local", "value");
            locked = false;
        } catch (UnsupportedOperationException | IllegalStateException exception) {
            locked = true;
        }
        out.println(registration.getName() + ":" + registration.getClassName() + ":"
                + registration.getInitParameter("mode") + ":" + params.get("mode") + ":"
                + registration.getInitParameter("local") + ":" + locked);
    }

    public static class Setup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            ServletRegistration report = context.getServletRegistration("report");
            FilterRegistration filter = context.getFilterRegistration("audit");
            context.setAttribute("startup-registrations", report.getMappings().contains("/probe/*")
                    + ":" + report.getRunAsRole() + ":" + filter.getServletNameMappings().contains("report"));
        }
    }

    public static class Audit implements Filter {
        @Override
        public void init(FilterConfig config) {
            ServletContext context = config.getServletContext();
            context.setAttribute("filter-registrations", config.getInitParameter("mode") + ":"
                    + context.getFilterRegistration(config.getFilterName()).getInitParameter("mode"));
        }

        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
        }
    }

    public static class Global implements Filter {
        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
        }
    }

    public static class Unmapped extends HttpServlet {}

    @WebServlet(name = "annotations", urlPatterns = {"/annotation", "/annotation-alt"},
            initParams = @WebInitParam(name = "mode", value = "annotation servlet"))
    public static class AnnotationServlet extends ServletRegistrationProbe {}

    @WebFilter(filterName = "ann-filter", urlPatterns = "/annotation",
            initParams = @WebInitParam(name = "mode", value = "annotation filter"))
    public static class AnnotationFilter extends Global {}
}
