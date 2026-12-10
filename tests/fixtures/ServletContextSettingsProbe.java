import java.io.IOException;
import java.io.PrintWriter;
import java.util.Collections;
import java.util.Enumeration;
import java.util.List;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.FilterConfig;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpSession;

public class ServletContextSettingsProbe extends HttpServlet {
    @Override
    public void init() {
        ServletContext context = getServletContext();
        context.setAttribute("servlet", phase(context, "servlet", 19)
                + ":" + getInitParameter("stored") + ":" + context.getInitParameter("stored"));
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        ServletContext context = getServletContext();
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        out.println(context.getAttribute("listener"));
        out.println(context.getAttribute("filter"));
        out.println(context.getAttribute("servlet"));
        out.println(context.getInitParameter("設定") + ":" + context.getInitParameter("stored")
                + ":" + context.getInitParameter("Stored"));
        List<String> names = Collections.list(context.getInitParameterNames());
        out.println(names.size() + ":" + names.contains("設定") + ":" + names.contains("filter")
                + ":" + names.contains("servlet") + ":" + names.contains("after-start"));
        try {
            context.setInitParameter("after-start", "invalid");
            out.println("unexpected");
        } catch (IllegalStateException exception) {
            out.println("parameter-locked");
        }
        try {
            context.setSessionTimeout(42);
            out.println("unexpected");
        } catch (IllegalStateException exception) {
            out.println("timeout-locked");
        }
        HttpSession session = request.getSession();
        out.println(context.getSessionTimeout() + ":" + session.getMaxInactiveInterval());
        if ("first".equals(request.getQueryString())) {
            session.setMaxInactiveInterval(123);
        }
    }

    private static String phase(ServletContext context, String name, int timeout) {
        boolean unicodeVisible = "résumé 🌐".equals(context.getInitParameter("設定"));
        int previous = context.getSessionTimeout();
        boolean added = context.setInitParameter(name, name + " value");
        context.setSessionTimeout(timeout);
        return unicodeVisible + ":" + previous + ":" + added + ":" + context.getSessionTimeout();
    }

    public static class Setup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            int descriptorTimeout = context.getSessionTimeout();
            Enumeration<String> before = context.getInitParameterNames();
            boolean inserted = context.setInitParameter("設定", "résumé 🌐");
            boolean existing = context.setInitParameter("stored", "ignored");
            boolean replaced = context.setInitParameter("設定", "ignored");
            boolean caseSensitive = context.setInitParameter("Stored", "upper-case");
            boolean stale = Collections.list(before).contains("設定");
            int nulls = 0;
            try {
                context.setInitParameter(null, "value");
            } catch (NullPointerException exception) {
                nulls++;
            }
            try {
                context.setInitParameter("key", null);
            } catch (NullPointerException exception) {
                nulls++;
            }
            try {
                context.getInitParameter(null);
            } catch (NullPointerException exception) {
                nulls++;
            }
            context.setSessionTimeout(0);
            int normalized = context.getSessionTimeout();
            context.setSessionTimeout(-3);
            int disabled = context.getSessionTimeout();
            context.setSessionTimeout(7);
            context.setAttribute("listener", descriptorTimeout + ":" + inserted + ":" + existing + ":"
                    + replaced + ":" + caseSensitive + ":" + stale + ":" + nulls + ":" + normalized + ":" + disabled);
        }
    }

    public static class StartupFilter implements Filter {
        @Override
        public void init(FilterConfig config) {
            ServletContext context = config.getServletContext();
            context.setAttribute("filter", phase(context, "filter", 13));
        }

        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
        }
    }
}
