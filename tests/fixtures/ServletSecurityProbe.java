import java.io.IOException;

import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletRequestEvent;
import jakarta.servlet.ServletRequestListener;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.HttpConstraint;
import jakarta.servlet.annotation.HttpMethodConstraint;
import jakarta.servlet.annotation.ServletSecurity;
import jakarta.servlet.annotation.ServletSecurity.EmptyRoleSemantic;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletSecurityProbe {
    public static class Endpoint extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.getWriter().println(request.getHttpServletMapping().getServletName()
                    + " " + request.getMethod() + " " + request.getDispatcherType());
        }
    }

    @ServletSecurity(@HttpConstraint(EmptyRoleSemantic.DENY))
    public abstract static class ClosedBase extends Endpoint {}

    @WebServlet(name = "closed", urlPatterns = {"/closed/*", "*.sealed"})
    public static final class Closed extends ClosedBase {}

    @WebServlet(name = "open", urlPatterns = {"/open", "/closed/unconstrained"})
    public static final class Open extends Endpoint {}

    @WebServlet(name = "readonly", urlPatterns = {"/readonly", "/closed/readonly"})
    @ServletSecurity(value = @HttpConstraint(EmptyRoleSemantic.DENY),
            httpMethodConstraints = @HttpMethodConstraint("GET"))
    public static final class ReadOnly extends Endpoint {}

    @WebServlet(name = "method", urlPatterns = "/closed/method/*")
    @ServletSecurity(httpMethodConstraints = @HttpMethodConstraint(
            value = "POST", emptyRoleSemantic = EmptyRoleSemantic.DENY))
    public static final class Method extends Endpoint {}

    @WebServlet(name = "relay", urlPatterns = "/relay")
    public static final class Relay extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException, ServletException {
            request.getRequestDispatcher("/closed/internal").forward(request, response);
        }
    }

    @WebServlet(name = "error", urlPatterns = "/denied")
    public static final class Forbidden extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.getWriter().println(request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE)
                    + " " + request.getDispatcherType()
                    + " " + request.getAttribute(RequestDispatcher.ERROR_REQUEST_URI)
                    + " " + request.getAttribute("request-initialized"));
        }
    }

    @WebFilter(urlPatterns = "/*")
    public static final class Before implements Filter {
        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            ((HttpServletResponse) response).setHeader("X-Request-Filter", "yes");
            chain.doFilter(request, response);
        }
    }

    @WebListener
    public static final class AddAlias implements ServletContextListener, ServletRequestListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            event.getServletContext().getServletRegistration("closed").addMapping("/alias");
        }

        @Override
        public void requestInitialized(ServletRequestEvent event) {
            event.getServletRequest().setAttribute("request-initialized", "initialized");
        }
    }
}
