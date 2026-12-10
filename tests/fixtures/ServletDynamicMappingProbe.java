import java.io.IOException;
import java.io.PrintWriter;
import java.util.Arrays;
import java.util.Collection;
import java.util.Set;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRegistration;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletMapping;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(name = "control", urlPatterns = {"/routing-control", "/taken"})
public class ServletDynamicMappingProbe extends HttpServlet {
    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        ServletContext context = getServletContext();
        String action = request.getParameter("action");
        if ("forward".equals(action)) {
            RequestDispatcher dispatcher = context.getRequestDispatcher("/live/prewarm");
            dispatcher.forward(request, response);
            return;
        }
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        if ("same-owner".equals(action)) {
            out.println(context.getAttribute("same-owner"));
        } else if ("late".equals(action)) {
            ServletRegistration target = context.getServletRegistration("mapped");
            out.println(attempt(() -> target.addMapping("/late")));
            out.println(target.getMappings().contains("/late"));
        } else {
            out.println(context.getAttribute("startup"));
            Collection<String> paths = context.getServletRegistration("mapped").getMappings();
            out.println(paths.size() + ":" + paths.containsAll(Arrays.asList(
                    "", "/", "/live/*", "/exact", "*.route", "/café", "/duplicate", "/live/tighter")));
        }
    }

    private static String attempt(Runnable operation) {
        try {
            operation.run();
            return "completed";
        } catch (RuntimeException failure) {
            return failure.getClass().getSimpleName();
        }
    }

    public static class Startup implements ServletContextListener {
        @Override public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            ServletRegistration target = context.getServletRegistration("mapped");
            Collection<String> before = target.getMappings();
            boolean initial = before.isEmpty();
            boolean parameter = target.setInitParameter("added", "listener");
            boolean registered = target.addMapping("/live/*", "/exact", "*.route", "/caf%C3%A9",
                    "/duplicate", "/duplicate", "", "/").isEmpty();
            boolean overlap = target.addMapping("/live/tighter").isEmpty();
            Set<String> conflicts = target.addMapping("/blocked", "/taken");
            boolean rollback = conflicts.size() == 1 && conflicts.contains("/taken");
            conflicts.clear();
            before.add("/detached");
            Collection<String> paths = target.getMappings();
            boolean detached = !paths.contains("/detached") && !paths.contains("/blocked");
            String nullArray = attempt(() -> target.addMapping((String[]) null));
            String empty = attempt(() -> target.addMapping());
            String nullItem = attempt(() -> target.addMapping("/null-batch", null));
            String relative = attempt(() -> target.addMapping("relative"));
            String escape = attempt(() -> target.addMapping("/bad%xx"));
            context.setAttribute("startup", initial + ":" + parameter + ":" + registered + ":"
                    + overlap + ":" + rollback + ":" + detached + ":" + nullArray + ":" + empty
                    + ":" + nullItem + ":" + relative + ":" + escape + ":"
                    + target.getMappings().contains("/null-batch"));
            Set<String> same = target.addMapping("/exact");
            context.setAttribute("same-owner", same.isEmpty() + ":" + same.contains("/exact"));
        }
    }

    public static class Mapped extends HttpServlet {
        private String init;

        @Override public void init() {
            init = getInitParameter("base") + ":" + getInitParameter("added");
        }

        @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.setContentType("text/plain;charset=UTF-8");
            HttpServletMapping mapping = request.getHttpServletMapping();
            response.getWriter().println(init + ":" + request.getDispatcherType() + ":"
                    + request.getServletPath() + ":" + request.getPathInfo() + ":"
                    + mapping.getPattern() + ":" + mapping.getMappingMatch() + ":"
                    + mapping.getMatchValue() + ":" + mapping.getServletName());
        }
    }

    public static class NamedFilter implements Filter {
        @Override public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            ((HttpServletResponse) response).addHeader("X-Named-Filter", request.getDispatcherType().name());
            chain.doFilter(request, response);
        }
    }

    @WebFilter(filterName = "path", urlPatterns = "/live/*",
            dispatcherTypes = {DispatcherType.REQUEST, DispatcherType.FORWARD})
    public static class PathFilter implements Filter {
        @Override public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            ((HttpServletResponse) response).addHeader("X-Path-Filter", request.getDispatcherType().name());
            chain.doFilter(request, response);
        }
    }
}
