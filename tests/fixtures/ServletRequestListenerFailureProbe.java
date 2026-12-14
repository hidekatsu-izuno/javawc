import java.io.IOException;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public class ServletRequestListenerFailureProbe extends HttpServlet {
    private static String trace = "";

    private static String path(ServletRequest request) {
        return ((HttpServletRequest) request).getServletPath();
    }

    private static void record(ServletRequest request, String event) {
        if (!path(request).equals("/snapshot")) trace += event + ";";
    }

    public static class First implements ServletRequestListener {
        public void requestInitialized(ServletRequestEvent event) {
            record(event.getServletRequest(), "init-first");
        }

        public void requestDestroyed(ServletRequestEvent event) {
            record(event.getServletRequest(), "destroy-first");
        }
    }

    public static class Failure implements ServletRequestListener, ServletRequestAttributeListener {
        public void requestInitialized(ServletRequestEvent event) {
            ServletRequest request = event.getServletRequest();
            record(request, "init-failure");
            if (path(request).equals("/init")) throw new IllegalStateException("init");
        }

        public void requestDestroyed(ServletRequestEvent event) {
            ServletRequest request = event.getServletRequest();
            record(request, "destroy-failure");
            if (!path(request).equals("/snapshot")) throw new IllegalStateException("destroy");
        }

        public void attributeAdded(ServletRequestAttributeEvent event) {
            ServletRequest request = event.getServletRequest();
            if (event.getValue() instanceof IllegalStateException failure) {
                record(request, "error-attribute:" + failure.getMessage() + ":"
                    + (request.getAttribute(RequestDispatcher.ERROR_EXCEPTION) == failure));
            }
        }
    }

    public static class Last implements ServletRequestListener {
        public void requestInitialized(ServletRequestEvent event) {
            record(event.getServletRequest(), "init-last");
        }

        public void requestDestroyed(ServletRequestEvent event) {
            record(event.getServletRequest(), "destroy-last");
        }
    }

    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        if (path(request).equals("/snapshot")) {
            response.getWriter().print(trace);
            trace = "";
            return;
        }
        record(request, "service");
        if (request.getDispatcherType() == DispatcherType.ERROR) {
            response.getWriter().print("unexpected error dispatch");
            return;
        }
        response.setStatus(201);
        response.setHeader("X-Before-Listener", "preserved");
        response.getWriter().print("service response");
        if (path(request).equals("/flushed")) response.flushBuffer();
        if (path(request).equals("/async")) {
            AsyncContext cycle = request.startAsync();
            cycle.start(cycle::complete);
        }
    }
}
