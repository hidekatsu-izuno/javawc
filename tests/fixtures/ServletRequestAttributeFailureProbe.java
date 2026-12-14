import java.io.IOException;
import java.util.Set;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public class ServletRequestAttributeFailureProbe extends HttpServlet {
    private static final IllegalStateException FIRST = new IllegalStateException("first");
    private static final IllegalArgumentException SECOND = new IllegalArgumentException("second");
    private static String trace = "";

    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> classes, ServletContext context) {
            context.addListener(new Failing("dynamic", SECOND));
            context.addListener(new Observing("last", SECOND));
        }
    }

    public static class First extends Failing {
        public First() { super("first", FIRST); }
    }

    public static class Middle extends Observing {
        public Middle() { super("middle", FIRST); }
    }

    public abstract static class AttributeListener implements ServletRequestAttributeListener {
        protected abstract void valueChanged(String change, ServletRequestAttributeEvent event);

        private void changed(String change, ServletRequestAttributeEvent event) {
            if (event.getName().equals("probe")) {
                valueChanged(change, event);
            } else if (event.getValue() == FIRST || event.getValue() == SECOND) {
                trace += "exception-event:" + change + ";";
            }
        }

        public void attributeAdded(ServletRequestAttributeEvent event) { changed("add", event); }
        public void attributeReplaced(ServletRequestAttributeEvent event) { changed("replace", event); }
        public void attributeRemoved(ServletRequestAttributeEvent event) { changed("remove", event); }
    }

    public static class Failing extends AttributeListener {
        private final String name;
        private final RuntimeException exception;

        Failing(String name, RuntimeException exception) {
            this.name = name;
            this.exception = exception;
        }

        protected void valueChanged(String change, ServletRequestAttributeEvent event) {
            trace += name + ":" + change + ":" + event.getValue() + ";";
            throw exception;
        }
    }

    public static class Observing extends AttributeListener {
        private final String name;
        private final RuntimeException exception;

        Observing(String name, RuntimeException exception) {
            this.name = name;
            this.exception = exception;
        }

        protected void valueChanged(String change, ServletRequestAttributeEvent event) {
            ServletRequest request = event.getServletRequest();
            trace += name + ":" + (request.getAttribute(RequestDispatcher.ERROR_EXCEPTION) == exception)
                + ":" + request.getAttribute("probe") + ";";
        }
    }

    private static class CompletionTrace implements AsyncListener {
        private final ServletRequest request;
        private final boolean recover;

        CompletionTrace(ServletRequest request, boolean recover) {
            this.request = request;
            this.recover = recover;
        }

        public void onError(AsyncEvent event) {
            trace += "async-error:" + (event.getThrowable() == SECOND) + ":"
                + (request.getAttribute(RequestDispatcher.ERROR_EXCEPTION) == SECOND) + ";";
            if (recover) event.getAsyncContext().complete();
        }

        public void onComplete(AsyncEvent event) { trace += "async-complete;"; }
        public void onTimeout(AsyncEvent event) { trace += "unexpected-timeout;"; }
        public void onStartAsync(AsyncEvent event) { trace += "unexpected-restart;"; }
    }

    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        String path = request.getServletPath();
        if (path.equals("/snapshot")) {
            response.getWriter().print(trace);
            trace = "";
            return;
        }
        request.setAttribute("probe", "one");
        request.setAttribute("probe", "two");
        request.removeAttribute("probe");
        boolean recorded = request.getAttribute(RequestDispatcher.ERROR_EXCEPTION) == SECOND;
        if (path.equals("/handled")) {
            request.removeAttribute(RequestDispatcher.ERROR_EXCEPTION);
        }
        response.setStatus(201);
        response.setHeader("X-Attribute-Result", Boolean.toString(recorded));
        response.getWriter().print("handler completed");
        if (path.equals("/flushed")) response.flushBuffer();
        if (path.startsWith("/async")) {
            AsyncContext cycle = request.startAsync();
            cycle.setTimeout(2000);
            cycle.addListener(new CompletionTrace(request, path.equals("/async-recover")));
            if (path.equals("/async-completing")) cycle.complete();
        }
    }
}
