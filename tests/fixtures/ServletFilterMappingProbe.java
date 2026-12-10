import jakarta.servlet.DispatcherType;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.FilterConfig;
import jakarta.servlet.FilterRegistration;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

import java.io.IOException;
import java.util.Collection;
import java.util.EnumSet;

public class ServletFilterMappingProbe {
    private static String checks;

    private enum OtherDispatcher { SAMPLE }

    public static class Startup implements ServletContextListener {
        @Override
        @SuppressWarnings({"rawtypes", "unchecked"})
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            FilterRegistration before = context.getFilterRegistration("before-a");
            FilterRegistration after = context.getFilterRegistrations().get("after");
            FilterRegistration.Dynamic wild = (FilterRegistration.Dynamic) context.getFilterRegistration("wild");
            Collection<String> oldSnapshot = before.getUrlPatternMappings();
            after.addMappingForUrlPatterns(EnumSet.noneOf(DispatcherType.class), true, "/target/*", "*.special");
            before.addMappingForUrlPatterns(EnumSet.of(DispatcherType.REQUEST, DispatcherType.FORWARD),
                    false, "/target/*", "/caf%C3%A9");
            before.addMappingForServletNames(null, false, "target", "future");
            context.getFilterRegistration("before-b").addMappingForUrlPatterns(null, false, "/target/*");
            after.addMappingForUrlPatterns(EnumSet.of(DispatcherType.INCLUDE), true, "/target/*");
            wild.addMappingForServletNames(EnumSet.of(DispatcherType.INCLUDE), true, "*", "ignored");
            wild.addMappingForUrlPatterns(EnumSet.of(DispatcherType.FORWARD), true, "*", "/ignored");

            Collection<String> current = before.getUrlPatternMappings();
            boolean paths = current.size() == 2 && current.contains("/target/*") && current.contains("/café");
            current.clear();
            Collection<String> names = before.getServletNameMappings();
            checks = oldSnapshot.isEmpty() + ":" + paths + ":" + (before.getUrlPatternMappings().size() == 2)
                    + ":" + (names.size() == 2 && names.contains("target") && names.contains("future"))
                    + ":" + (wild.getServletNameMappings().isEmpty() && wild.getUrlPatternMappings().isEmpty());

            try {
                after.addMappingForUrlPatterns(null, true, "/bad-batch", "bad-pattern");
                checks += ":accepted";
            } catch (IllegalArgumentException expected) {
                checks += ":invalid";
            }
            try {
                after.addMappingForServletNames(null, true, "target", null);
                checks += ":accepted";
            } catch (IllegalArgumentException expected) {
                checks += ":null";
            }
            try {
                after.addMappingForServletNames(null, true);
                checks += ":accepted";
            } catch (IllegalArgumentException expected) {
                checks += ":empty";
            }
            try {
                after.addMappingForServletNames((EnumSet) EnumSet.of(OtherDispatcher.SAMPLE), true, "target");
                checks += ":accepted";
            } catch (ClassCastException expected) {
                checks += ":type";
            }
        }
    }

    public static class TraceFilter implements Filter {
        private String name;

        @Override
        public void init(FilterConfig config) {
            name = config.getFilterName();
        }

        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            String trace = (String) request.getAttribute("trace");
            request.setAttribute("trace", (trace == null ? "" : trace) + name + ",");
            chain.doFilter(request, response);
        }
    }

    public static class Entry extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException, ServletException {
            response.setContentType("text/plain;charset=UTF-8");
            String path = request.getPathInfo();
            if ("/forward".equals(path)) {
                request.getRequestDispatcher("/target/one").forward(request, response);
            } else if ("/include".equals(path)) {
                request.getRequestDispatcher("/target/one").include(request, response);
            } else if ("/named".equals(path)) {
                getServletContext().getNamedDispatcher("target").forward(request, response);
            } else if ("/late".equals(path)) {
                FilterRegistration registration = getServletContext().getFilterRegistration("after");
                try {
                    registration.addMappingForUrlPatterns(null, true, "/late");
                    response.getWriter().print("urls=allowed|");
                } catch (IllegalStateException expected) {
                    response.getWriter().print("urls=closed|");
                }
                try {
                    registration.addMappingForServletNames(null, true, "target");
                    response.getWriter().println("names=allowed");
                } catch (IllegalStateException expected) {
                    response.getWriter().println("names=closed");
                }
            } else {
                response.getWriter().println(checks);
            }
        }
    }

    public static class Target extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.setContentType("text/plain;charset=UTF-8");
            response.getWriter().println(request.getDispatcherType().name() + "|" + request.getAttribute("trace"));
        }
    }
}
