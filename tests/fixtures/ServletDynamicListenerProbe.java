import java.io.IOException;
import java.util.EventListener;
import java.util.Set;
import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public class ServletDynamicListenerProbe extends HttpServlet {
    static String trace = "";
    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> classes, ServletContext context) {
            context.addListener(new Context());
            context.addListener(new Requests("instance"));
            context.addListener(Requests.class);
            context.addListener("ServletDynamicListenerProbe$Named");
            context.addListener(new Events());
            try {
                context.addListener(NoDefault.class);
            } catch (IllegalArgumentException expected) { trace += "constructor "; }
            try {
                context.addListener(new EventListener() {});
            } catch (IllegalArgumentException expected) { trace += "invalid "; }
            try {
                context.addListener("not.a.Listener");
            } catch (IllegalArgumentException expected) { trace += "missing "; }
        }
    }

    public static class Context implements ServletContextListener {
        public void contextDestroyed(ServletContextEvent event) {
            System.out.println("listener-stop context");
        }
        public void contextInitialized(ServletContextEvent event) {
            trace += "context ";
            event.getServletContext().setAttribute("probe", "hello");
        }
    }

    public static class Declared implements ServletContextListener {
        public void contextInitialized(ServletContextEvent event) {
            trace += "declared ";
            event.getServletContext().addListener(new Requests("late"));
            try {
                event.getServletContext().addListener(new Context());
            } catch (IllegalArgumentException expected) { trace += "rejected "; }
        }
    }

    public static class Requests implements ServletRequestListener {
        private final String name;
        private int count;
        public Requests() { this("class"); }
        public Requests(String name) { this.name = name; }
        public void requestInitialized(ServletRequestEvent event) { trace += "+" + name + ++count + " "; }
        public void requestDestroyed(ServletRequestEvent event) { trace += "-" + name + " "; }
    }
    public static class NoDefault extends Requests {
        public NoDefault(String name) { super(name); }
    }
    public static class Named extends Requests {
        @PostConstruct private void ready() { trace += "ready "; }
        @PreDestroy private void release() { System.out.println("listener-stop named"); }
        public Named() { super("named"); }
    }
    public static class Events implements ServletContextAttributeListener,
            ServletRequestAttributeListener, HttpSessionAttributeListener, HttpSessionListener,
            HttpSessionIdListener {
        public void attributeAdded(ServletContextAttributeEvent event) {
            if ("probe".equals(event.getName())) trace += "context-attr ";
        }
        public void attributeAdded(ServletRequestAttributeEvent event) {
            if ("probe".equals(event.getName())) trace += "request-attr ";
        }
        public void attributeAdded(HttpSessionBindingEvent event) {
            if ("probe".equals(event.getName())) trace += "session-attr ";
        }
        public void sessionCreated(HttpSessionEvent event) { trace += "create "; }
        public void sessionIdChanged(HttpSessionEvent event, String old) { trace += "rotate "; }
        public void sessionDestroyed(HttpSessionEvent event) { trace += "destroy "; }
    }
    protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        req.setAttribute("probe", "request");
        HttpSession session = req.getSession();
        session.setAttribute("probe", "session");
        req.changeSessionId();
        session.invalidate();
        try {
            getServletContext().addListener(new Requests());
        } catch (IllegalStateException expected) { trace += "closed "; }
        res.getWriter().println(trace);
        trace = "";
    }
}
