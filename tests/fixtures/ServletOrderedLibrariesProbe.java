import java.io.IOException;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import jakarta.servlet.ServletContainerInitializer;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.annotation.HandlesTypes;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletOrderedLibrariesProbe extends HttpServlet {
    private static final String WRITE_KEY = ServletContext.ORDERED_LIBS;
    public interface Marker {}

    @HandlesTypes(Marker.class)
    public static final class Bootstrap implements ServletContainerInitializer {
        @Override
        public void onStartup(Set<Class<?>> matches, ServletContext context) {
            context.setAttribute("startup-libraries", context.getAttribute(ServletContext.ORDERED_LIBS));
            String classes = "";
            if (matches != null) {
                for (String name : new String[] {"Alpha", "Beta", "Excluded"}) {
                    for (Class<?> match : matches) {
                        if (match.getSimpleName().equals(name)) {
                            classes += name + ";";
                        }
                    }
                }
            }
            context.setAttribute("matches", classes);
        }
    }

    public abstract static class Library implements ServletContainerInitializer, Marker {
        @Override
        public void onStartup(Set<Class<?>> matches, ServletContext context) {
            String name = getClass().getSimpleName();
            context.setAttribute(name, Boolean.TRUE);
            Object ordered = context.getAttribute(ServletContext.ORDERED_LIBS);
            if (ordered != null) {
                String previous = (String) context.getAttribute("sequence");
                context.setAttribute("sequence", (previous == null ? "" : previous) + name + ";");
            }
        }
    }

    public static final class Alpha extends Library {}
    public static final class Beta extends Library {}
    public static final class Excluded extends Library {}

    public static final class Listener implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            Object libraries = context.getAttribute(ServletContext.ORDERED_LIBS);
            context.setAttribute("listener-same-list",
                    libraries == context.getAttribute("startup-libraries"));
        }
    }

    @Override
    @SuppressWarnings("unchecked")
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        ServletContext context = getServletContext();
        List<String> libraries = (List<String>) context.getAttribute(ServletContext.ORDERED_LIBS);
        response.getWriter().println("libraries=" + libraries);
        response.getWriter().println("enumerated=" + Collections.list(context.getAttributeNames())
                .contains(ServletContext.ORDERED_LIBS));
        response.getWriter().println("identity=" + context.getAttribute("listener-same-list") + ":"
                + (libraries == context.getAttribute("startup-libraries")));
        response.getWriter().println("matches=" + context.getAttribute("matches"));
        response.getWriter().println("scis=" + context.getAttribute("Alpha") + ":"
                + context.getAttribute("Beta") + ":" + context.getAttribute("Excluded"));
        response.getWriter().println("params=" + context.getInitParameter("Alpha") + ":"
                + context.getInitParameter("Beta") + ":" + context.getInitParameter("Excluded"));
        response.getWriter().println("sequence=" + context.getAttribute("sequence"));
        if (libraries != null) {
            libraries.add("test.jar");
            boolean visible = ((List<?>) context.getAttribute(ServletContext.ORDERED_LIBS)).contains("test.jar");
            libraries.remove(libraries.size() - 1);
            response.getWriter().println("live-list=" + visible);
            Object replacement = new Object();
            context.setAttribute(WRITE_KEY, replacement);
            response.getWriter().println("replaced=" + (context.getAttribute(ServletContext.ORDERED_LIBS) == replacement));
            context.removeAttribute(WRITE_KEY);
            response.getWriter().println("removed=" + (context.getAttribute(ServletContext.ORDERED_LIBS) == null)
                    + ":" + !Collections.list(context.getAttributeNames()).contains(WRITE_KEY));
            context.setAttribute(WRITE_KEY, libraries);
        }
    }
}
