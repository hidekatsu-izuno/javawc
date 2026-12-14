import java.io.IOException;
import java.util.Set;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public class ServletContextListenerFailureProbe extends HttpServlet {
    private static void record(String phase, String name) {
        System.out.println("context-failure " + phase + " " + name);
    }

    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> classes, ServletContext context) {
            if (!"construct".equals(context.getInitParameter("mode"))) {
                context.addListener(new Listener("dynamic", true));
                context.addListener(new Listener("tail", false));
            }
        }
    }

    public static class Listener implements ServletContextListener {
        private final String name;
        private final boolean fails;

        Listener(String name, boolean fails) {
            this.name = name;
            this.fails = fails;
            record("construct", name);
        }

        public void contextInitialized(ServletContextEvent event) {
            record("initialize", name);
            if (fails && "initialize".equals(event.getServletContext().getInitParameter("mode"))) {
                throw new IllegalStateException("probe-initialize-" + name);
            }
        }

        public void contextDestroyed(ServletContextEvent event) {
            record("destroy", name);
            if (fails) throw new IllegalStateException("probe-destroy-" + name);
        }
    }

    public static class First extends Listener {
        public First() { super("first", true); }
    }

    public static class Last extends Listener {
        public Last() { super("last", false); }
    }

    public static class Broken extends Listener {
        public Broken() {
            super("broken", true);
            throw new IllegalStateException("probe-construct-broken");
        }
    }

    public static class AlsoBroken extends Listener {
        public AlsoBroken() {
            super("also-broken", true);
            throw new IllegalStateException("probe-construct-also-broken");
        }
    }

    public void init() {
        record("servlet", "initialized");
    }

    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.getWriter().print("available");
    }
}
