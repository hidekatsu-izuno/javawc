import java.io.IOException;
import java.util.Set;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public class ServletScopeAttributeFailureProbe extends HttpServlet {
    private static String trace = "";
    private static ServletContext expectedContext;
    private static HttpSession expectedSession;

    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> classes, ServletContext context) {
            expectedContext = context;
            context.addListener(new Callbacks("dynamic", true));
            context.addListener(new Callbacks("last", false));
        }
    }

    public static class First extends Callbacks {
        public First() { super("first", true); }
    }

    public static class Middle extends Callbacks {
        public Middle() { super("middle", false); }
    }

    public static class Startup implements ServletContextListener, HttpSessionListener {
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            attempt(() -> context.setAttribute("probe-context", "one"));
            attempt(() -> context.setAttribute("probe-context", "two"));
            attempt(() -> context.removeAttribute("probe-context"));
        }

        public void sessionDestroyed(HttpSessionEvent event) {
            trace += "session-destroyed:" + (event.getSession() == expectedSession) + ";";
        }
    }

    private static void attempt(Runnable mutation) {
        try {
            mutation.run();
        } catch (RuntimeException escaped) {
            trace += "escaped:" + escaped.getMessage() + ";";
        }
    }

    public static class Callbacks implements ServletContextAttributeListener, HttpSessionAttributeListener {
        private final String name;
        private final boolean failing;

        Callbacks(String name, boolean failing) {
            this.name = name;
            this.failing = failing;
        }

        private void context(String change, ServletContextAttributeEvent event) {
            if (!event.getName().equals("probe-context")) return;
            ServletContext context = event.getServletContext();
            record("context", change, event.getValue(), context.getAttribute(event.getName()),
                context == expectedContext);
        }

        private void session(String change, HttpSessionBindingEvent event) {
            boolean invalidating = event.getName().equals("probe-invalidate");
            if (!invalidating && !event.getName().equals("probe-session")) return;
            HttpSession session = event.getSession();
            Object current = invalidating && change.equals("remove")
                ? "invalidating" : session.getAttribute(event.getName());
            record("session", change, event.getValue(), current, session == expectedSession);
        }

        private void record(String scope, String change, Object value, Object current, boolean sameSource) {
            trace += scope + ":" + name + ":" + change + ":" + value + ":" + current + ":" + sameSource + ";";
            if (failing) throw new IllegalStateException(scope + ":" + name);
        }

        public void attributeAdded(ServletContextAttributeEvent event) { context("add", event); }
        public void attributeReplaced(ServletContextAttributeEvent event) { context("replace", event); }
        public void attributeRemoved(ServletContextAttributeEvent event) { context("remove", event); }
        public void attributeAdded(HttpSessionBindingEvent event) { session("add", event); }
        public void attributeReplaced(HttpSessionBindingEvent event) { session("replace", event); }
        public void attributeRemoved(HttpSessionBindingEvent event) { session("remove", event); }
    }

    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        if (request.getServletPath().equals("/context")) {
            response.getWriter().print(trace + "context-cleared:"
                + (getServletContext().getAttribute("probe-context") == null) + ":"
                + (getServletContext().getAttribute(RequestDispatcher.ERROR_EXCEPTION) == null));
            trace = "";
            return;
        }
        HttpSession session = request.getSession();
        expectedSession = session;
        attempt(() -> session.setAttribute("probe-session", "one"));
        attempt(() -> session.setAttribute("probe-session", "two"));
        attempt(() -> session.removeAttribute("probe-session"));
        attempt(() -> session.setAttribute("probe-invalidate", "last-value"));
        attempt(session::invalidate);
        response.getWriter().print(trace + "request-unaffected:"
            + (request.getAttribute(RequestDispatcher.ERROR_EXCEPTION) == null));
        trace = "";
    }
}
