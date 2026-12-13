import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.servlet.*;
import jakarta.servlet.http.*;
import java.io.IOException;

public final class ServletLifecycleProbe {
    private static String events = "";

    public static final class Listener implements ServletContextListener {
        @PostConstruct private void setup() { events += "listener "; }
        public void contextInitialized(ServletContextEvent event) { events += "context "; }
        public void contextDestroyed(ServletContextEvent event) { events += "context-end "; }
        @PreDestroy private void release() { events += "listener-end "; }
    }

    public static final class Gate implements Filter {
        @PostConstruct private void setup() { events += "filter "; }
        public void init(FilterConfig config) { events += "gate "; }
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
        }
        public void destroy() { events += "gate-end "; }
        @PreDestroy private void release() { events += "filter-end "; }
    }

    public static class Base extends HttpServlet {
        @PostConstruct private void setup() { events += "base "; }
        @PreDestroy private void release() { events += "base-end "; }
    }

    public static final class Worker extends Base {
        private void configure() { events += "xml "; }
        private void cleanup() { events += "xml-end "; }
        public Worker() { events += "new "; }
        @PostConstruct private void setup() { events += "worker "; }
        public void init() { events += "init "; }
        protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws ServletException {
            events += "service ";
            throw new UnavailableException("removed");
        }
        public void destroy() { events += "destroy "; }
        @PreDestroy private void release() { events += "worker-end "; }
    }

    public static final class Report extends HttpServlet {
        protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(events.trim());
        }
    }
}
