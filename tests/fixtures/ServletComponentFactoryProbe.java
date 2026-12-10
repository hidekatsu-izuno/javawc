import java.io.IOException;
import java.io.PrintWriter;
import java.util.EventListener;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.FilterConfig;
import jakarta.servlet.Servlet;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.WebListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpSessionEvent;
import jakarta.servlet.http.HttpSessionIdListener;

@WebServlet("/components")
public class ServletComponentFactoryProbe extends HttpServlet {
    @Override
    @SuppressWarnings({"unchecked", "rawtypes"})
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        ServletContext context = getServletContext();
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        out.println(context.getAttribute("startup"));
        out.println(make(context));
        out.println(context.getServletRegistration("CreatedServlet") == null);
        out.println(failure(() -> context.createServlet(NoDefault.class)));
        out.println(failure(() -> context.createFilter(AbstractFilter.class)));
        out.println(failure(() -> context.createServlet(BrokenServlet.class)));
        out.println(failure(() -> context.createServlet(null)) + ":"
                + failure(() -> context.createFilter(null)) + ":"
                + failure(() -> context.createListener(null)));
        out.println(failure(() -> context.createServlet((Class) Untyped.class)) + ":"
                + failure(() -> context.createFilter((Class) Untyped.class)) + ":"
                + failure(() -> context.createListener((Class) Untyped.class)));
        out.println(Untyped.constructed);
        try {
            context.createListener(UnsupportedListener.class);
        } catch (IllegalArgumentException exception) {
            out.println(exception.getMessage() + ":" + UnsupportedListener.constructed);
        }
    }

    private static String make(ServletContext context) throws ServletException {
        CreatedServlet first = context.createServlet(CreatedServlet.class);
        Servlet second = context.createServlet(CreatedServlet.class);
        CreatedFilter filter = context.createFilter(CreatedFilter.class);
        CreatedListener listener = context.createListener(CreatedListener.class);
        return (first != second) + ":" + (first.getServletConfig() == null) + ":"
                + CreatedServlet.constructed + ":" + filter.initialized + ":"
                + listener.getClass().getSimpleName() + ":" + CreatedListener.initialized + ":"
                + (context.createListener(IdListener.class).getClass() == IdListener.class);
    }

    private interface FactoryCall {
        void run() throws ServletException;
    }

    private static String failure(FactoryCall callback) {
        try {
            callback.run();
            return "unexpected success";
        } catch (Exception exception) {
            String result = exception.getClass().getSimpleName();
            for (Throwable cause = exception.getCause(); cause != null; cause = cause.getCause()) {
                result += ":" + cause.getClass().getSimpleName();
            }
            return result;
        }
    }

    @WebListener
    public static class Startup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            try {
                context.setAttribute("startup", make(context));
            } catch (ServletException exception) {
                throw new IllegalStateException(exception);
            }
        }
    }

    public static class CreatedServlet extends HttpServlet {
        static int constructed;

        public CreatedServlet() {
            constructed++;
        }
    }

    public static class CreatedFilter implements Filter {
        boolean initialized;

        @Override
        public void init(FilterConfig config) {
            initialized = true;
        }

        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
        }
    }

    public static class CreatedListener implements ServletContextListener {
        static int initialized;

        @Override
        public void contextInitialized(ServletContextEvent event) {
            initialized++;
        }
    }

    public static class IdListener implements HttpSessionIdListener {
        @Override public void sessionIdChanged(HttpSessionEvent event, String previousId) {}
    }

    public static class NoDefault extends HttpServlet {
        public NoDefault(int ignored) {}
    }

    public abstract static class AbstractFilter implements Filter {}

    public static class BrokenServlet extends HttpServlet {
        public BrokenServlet() {
            throw new IllegalArgumentException("factory constructor failed");
        }
    }

    public static class Untyped {
        static int constructed;

        public Untyped() {
            constructed++;
        }
    }

    public static class UnsupportedListener implements EventListener {
        static int constructed;

        public UnsupportedListener() {
            constructed++;
        }
    }
}
