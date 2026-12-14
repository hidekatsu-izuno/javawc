import java.io.IOException;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.http.*;

public class ServletSessionBindingFailureProbe extends HttpServlet {
    private static final String KEY = "probe";
    private static String trace;
    private static HttpSessionBindingEvent bound;
    private static HttpSessionBindingEvent unbound;

    private static final class Binding implements HttpSessionBindingListener {
        private final String name;
        private final IllegalStateException bindFailure;
        private final IllegalStateException unbindFailure;

        Binding(String name, boolean failBind, boolean failUnbind) {
            this.name = name;
            bindFailure = failBind ? new IllegalStateException("bound:" + name) : null;
            unbindFailure = failUnbind ? new IllegalStateException("unbound:" + name) : null;
        }

        public void valueBound(HttpSessionBindingEvent event) {
            bound = event;
            trace += "bound:" + name + ":" + (event.getValue() == this) + ":"
                + event.getSession().getAttribute(KEY) + ";";
            if (bindFailure != null) throw bindFailure;
        }

        public void valueUnbound(HttpSessionBindingEvent event) {
            unbound = event;
            trace += "unbound:" + name + ":" + event.getValue() + ":" + current(event.getSession()) + ";";
            if (unbindFailure != null) throw unbindFailure;
        }

        public String toString() { return name; }
    }

    public static class Observer implements HttpSessionAttributeListener {
        public void attributeAdded(HttpSessionBindingEvent event) { observed("add", event); }
        public void attributeReplaced(HttpSessionBindingEvent event) { observed("replace", event); }
        public void attributeRemoved(HttpSessionBindingEvent event) { observed("remove", event); }

        private void observed(String change, HttpSessionBindingEvent event) {
            if (event.getName().equals(KEY)) {
                HttpSessionBindingEvent binding = change.equals("remove") ? unbound : bound;
                trace += change + ":" + event.getValue() + ":" + current(event.getSession())
                    + ":" + (event == binding) + ";";
                bound = unbound = null;
            }
        }
    }

    private static Object current(HttpSession session) {
        try {
            return session.getAttribute(KEY);
        } catch (IllegalStateException unavailable) {
            return "invalid";
        }
    }

    private static void attempt(Runnable operation, RuntimeException expected) {
        try {
            operation.run();
            trace += "returned;";
        } catch (RuntimeException escaped) {
            trace += "threw:" + (escaped == expected) + ";";
        }
    }

    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        trace = "";
        bound = unbound = null;
        HttpSession session = request.getSession();
        switch (request.getServletPath()) {
            case "/replacement": {
                Binding first = new Binding("first", true, true);
                attempt(() -> session.setAttribute(KEY, first), first.bindFailure);
                attempt(() -> session.setAttribute(KEY, "replacement"), first.unbindFailure);
                break;
            }
            case "/listeners":
                session.setAttribute(KEY, new Binding("one", false, false));
                Binding second = new Binding("two", false, false);
                session.setAttribute(KEY, second);
                session.setAttribute(KEY, second);
                session.invalidate();
                break;
            case "/remove":
            case "/clear": {
                Binding direct = new Binding("direct", false, true);
                session.setAttribute(KEY, direct);
                if (request.getServletPath().equals("/clear")) {
                    attempt(() -> session.setAttribute(KEY, null), direct.unbindFailure);
                } else {
                    attempt(() -> session.removeAttribute(KEY), direct.unbindFailure);
                }
                session.setAttribute(KEY, new Binding("safe", false, false));
                session.removeAttribute(KEY);
                break;
            }
            case "/invalidate": {
                Binding expired = new Binding("expired", false, true);
                session.setAttribute(KEY, expired);
                attempt(session::invalidate, expired.unbindFailure);
                break;
            }
        }
        response.getWriter().print(trace + "current:" + current(session) + ";request-unaffected:"
            + (request.getAttribute(RequestDispatcher.ERROR_EXCEPTION) == null));
    }
}
