import java.io.IOException;
import java.util.Set;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public class ServletListenerContextProbe extends HttpServlet {
    private static ServletContext ordinary;
    private static ServletContext restricted;
    private static RequestDispatcher namedAtStartup;
    private static String trace = "";

    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> classes, ServletContext context) {
            ordinary = context;
            namedAtStartup = context.getNamedDispatcher("probe");
            trace += "initializer:" + dispatchers(context) + ":" + invalidPath(context, "")
                + ":" + invalidPath(context, "listener-context") + "\n";
            context.setInitParameter("mode", "startup");
            context.addListener(new Programmatic());
            context.addListener(Second.class);
        }
    }

    public static class Declared implements ServletContextListener {
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            trace += "declared:" + (context == ordinary && event.getSource() == context)
                + ":" + context.getServletRegistrations().containsKey("probe")
                + ":" + dispatchers(context) + "\n";
        }

        public void contextDestroyed(ServletContextEvent event) {
            System.out.println("listener-context-stop declared:" + (event.getServletContext() == ordinary)
                + ":" + dispatchers(event.getServletContext()));
        }
    }

    private static String dispatchers(ServletContext context) {
        return (context.getRequestDispatcher("/listener-context?via=path") != null)
            + ":" + (context.getNamedDispatcher("probe") != null);
    }

    private static boolean invalidPath(ServletContext context, String path) {
        try {
            context.getRequestDispatcher(path);
            return false;
        } catch (IllegalArgumentException expected) {
            return true;
        }
    }

    private static String access(Runnable operation) {
        try {
            operation.run();
            return "allowed";
        } catch (UnsupportedOperationException expected) {
            return "restricted";
        }
    }

    public static class Programmatic implements ServletContextListener {
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            restricted = context;
            trace += "programmatic:" + (context != ordinary && event.getSource() == context)
                + ":" + context.getInitParameter("mode")
                + ":" + context.getContextPath().equals(ordinary.getContextPath())
                + ":" + dispatchers(context) + "\n";
            context.setAttribute("listener-probe", "shared");
            trace += "mutations:"
                + access(() -> context.setInitParameter("blocked", "bad")) + ":"
                + access(() -> context.addListener(Second.class)) + ":"
                + access(() -> context.declareRoles("blocked")) + ":"
                + access(() -> context.setResponseCharacterEncoding("UTF-8")) + "\n";
            trace += "getters:"
                + access(() -> context.getServletRegistrations()) + ":"
                + access(() -> context.getFilterRegistration("missing")) + ":"
                + access(() -> context.getSessionCookieConfig()) + ":"
                + access(() -> context.getEffectiveMajorVersion()) + ":"
                + access(() -> context.getClassLoader()) + ":"
                + access(() -> context.getSessionTimeout()) + ":"
                + access(() -> context.getEffectiveMinorVersion()) + ":"
                + access(() -> context.getDefaultSessionTrackingModes()) + ":"
                + access(() -> context.getEffectiveSessionTrackingModes()) + ":"
                + access(() -> context.getJspConfigDescriptor()) + ":"
                + access(() -> context.getRequestCharacterEncoding()) + ":"
                + access(() -> context.getResponseCharacterEncoding()) + "\n";
        }

        public void contextDestroyed(ServletContextEvent event) {
            System.out.println("listener-context-stop programmatic:"
                + (event.getServletContext() == restricted && event.getSource() == restricted)
                + ":" + access(() -> restricted.getServletRegistrations()));
        }
    }

    public static class Second implements ServletContextListener {
        public void contextInitialized(ServletContextEvent event) {
            trace += "second:" + (event.getServletContext() == restricted)
                + ":" + event.getServletContext().getAttribute("listener-probe") + "\n";
        }

        public void contextDestroyed(ServletContextEvent event) {
            System.out.println("listener-context-stop second:" + (event.getServletContext() == restricted));
        }
    }

    public static class StartupFilter implements Filter {
        public void init(FilterConfig config) {
            trace += "filter:" + dispatchers(config.getServletContext()) + "\n";
        }

        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws ServletException, IOException {
            chain.doFilter(request, response);
        }
    }

    public void init() {
        trace += "servlet:" + dispatchers(getServletContext()) + "\n";
    }

    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        if (request.getDispatcherType() == DispatcherType.INCLUDE) {
            response.getWriter().println("include:" + request.getParameter("via"));
            return;
        }
        response.getWriter().print(trace + "request:"
            + (getServletContext() == ordinary) + ":"
            + getServletContext().getAttribute("listener-probe") + ":"
            + access(() -> getServletContext().getServletRegistrations()) + ":"
            + access(() -> restricted.getServletRegistrations()) + ":"
            + (getServletContext().getInitParameter("blocked") == null)
            + ":" + dispatchers(getServletContext()) + ":" + invalidPath(getServletContext(), "") + "\n");
        namedAtStartup.include(request, response);
        getServletContext().getRequestDispatcher("/listener-context?via=path").include(request, response);
    }
}
