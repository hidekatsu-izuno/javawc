import java.io.IOException;
import java.io.PrintWriter;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.FilterConfig;
import jakarta.servlet.Registration;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebInitParam;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(name = "lazy", urlPatterns = "/registration-init",
        initParams = @WebInitParam(name = "base", value = "annotation"))
public class ServletRegistrationInitProbe extends HttpServlet {
    @Override public void init() {
        getServletContext().setAttribute("lazy-init",
                values(getInitParameter("base"), getInitParameter("one"), getInitParameter("two"),
                        getInitParameterNames()));
    }

    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        ServletContext context = getServletContext();
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        String mode = request.getParameter("late");
        if (mode != null) {
            Registration target = "filter".equals(mode) ? context.getFilterRegistration("filter")
                    : context.getServletRegistration("lazy");
            out.println(attempt(() -> target.setInitParameter("late-one", mode)));
            out.println(attempt(() -> target.setInitParameters(Collections.singletonMap("late-two", mode))));
            out.println(target.getInitParameter("late-one") + ":" + target.getInitParameter("late-two"));
            FilterConfig filter = (FilterConfig) context.getAttribute("filter-config");
            out.println(filter.getInitParameter("late-one") + ":" + filter.getInitParameter("late-two"));
            return;
        }
        for (String key : Arrays.asList("first", "second", "filter-init", "eager-init", "lazy-init")) {
            out.println(context.getAttribute(key));
        }
    }

    private static String values(String base, String one, String two, Enumeration<String> names) {
        return base + ":" + one + ":" + two + ":"
                + Collections.list(names).containsAll(Arrays.asList("base", "one", "two", "three"));
    }

    private static String attempt(Runnable operation) {
        try {
            operation.run();
            return "completed";
        } catch (RuntimeException failure) {
            return failure.getClass().getSimpleName();
        }
    }

    private static String change(Registration registration, String prefix) {
        Map<String, String> before = registration.getInitParameters();
        boolean duplicate = registration.setInitParameter("base", "ignored");
        boolean added = registration.setInitParameter("one", prefix + "-one");
        Map<String, String> conflicting = new LinkedHashMap<>();
        conflicting.put("base", "ignored");
        conflicting.put("one", "ignored");
        conflicting.put("missing", "do not apply");
        Set<String> clashes = registration.setInitParameters(conflicting);
        boolean allOrNothing = clashes.size() == 2 && clashes.contains("base")
                && clashes.contains("one") && registration.getInitParameter("missing") == null;
        clashes.clear();

        Map<String, String> invalid = new LinkedHashMap<>();
        invalid.put("should-not-appear", "valid");
        invalid.put("null-value", null);
        String invalidResult = attempt(() -> registration.setInitParameters(invalid));
        String invalidKey = attempt(() -> registration.setInitParameter(null, "invalid"));
        Map<String, String> accepted = new LinkedHashMap<>();
        accepted.put("two", prefix + "-two");
        accepted.put("three", prefix + "-three");
        boolean noConflicts = registration.setInitParameters(accepted).isEmpty();
        accepted.put("two", "different");
        boolean immutable;
        try {
            before.put("ignored", "value");
            immutable = false;
        } catch (RuntimeException expected) {
            immutable = true;
        }
        return prefix + ":" + duplicate + ":" + added + ":" + allOrNothing + ":" + invalidResult
                + ":" + invalidKey + ":" + (registration.getInitParameter("should-not-appear") == null)
                + ":" + noConflicts + ":" + immutable + ":" + before.size() + ":"
                + registration.getInitParameter("two");
    }

    public static class First implements ServletContextListener {
        @Override public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            context.setAttribute("first", change(context.getServletRegistration("lazy"), "lazy") + "\n"
                    + change(context.getServletRegistration("eager"), "eager") + "\n"
                    + change(context.getFilterRegistration("filter"), "filter"));
        }
    }

    public static class Second implements ServletContextListener {
        @Override public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            Map<String, String> lazy = context.getServletRegistrations().get("lazy").getInitParameters();
            Map<String, String> eager = context.getServletRegistrations().get("eager").getInitParameters();
            Map<String, String> filter = context.getFilterRegistrations().get("filter").getInitParameters();
            context.setAttribute("second", lazy.get("three") + ":" + eager.get("three") + ":"
                    + filter.get("three"));
        }
    }

    public static class Eager extends HttpServlet {
        @Override public void init() {
            getServletContext().setAttribute("eager-init",
                    values(getInitParameter("base"), getInitParameter("one"), getInitParameter("two"),
                            getInitParameterNames()));
        }
    }

    @WebFilter(filterName = "filter", urlPatterns = "/registration-init",
            initParams = @WebInitParam(name = "base", value = "annotation-filter"))
    public static class InitialiseFilter implements Filter {
        @Override public void init(FilterConfig config) {
            config.getServletContext().setAttribute("filter-init",
                    values(config.getInitParameter("base"), config.getInitParameter("one"),
                            config.getInitParameter("two"), config.getInitParameterNames()));
            config.getServletContext().setAttribute("filter-config", config);
        }

        @Override public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
        }
    }
}
