import java.io.IOException;
import java.security.Principal;

import jakarta.servlet.DispatcherType;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletRequestEvent;
import jakarta.servlet.ServletRequestListener;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.HttpConstraint;
import jakarta.servlet.annotation.HttpMethodConstraint;
import jakarta.servlet.annotation.ServletSecurity;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletBasicAuthProbe {
    private static String identity(HttpServletRequest request) {
        HttpServletRequest wrapped = new HttpServletRequestWrapper(request);
        Principal principal = wrapped.getUserPrincipal();
        return wrapped.getAuthType() + "/" + wrapped.getRemoteUser() + "/"
                + (principal == null ? null : principal.getName()) + "/"
                + (principal == request.getUserPrincipal()) + "/"
                + wrapped.isUserInRole("writer") + "/" + wrapped.isUserInRole("reader") + "/"
                + wrapped.isUserInRole("**") + "/" + wrapped.isUserInRole("*") + "/"
                + wrapped.isUserInRole(null);
    }

    public static class Endpoint extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException, ServletException {
            if (request.getDispatcherType() == DispatcherType.REQUEST
                    && request.getParameter("forward") != null) {
                request.getRequestDispatcher("/open").forward(request, response);
                return;
            }
            response.getWriter().println(request.getDispatcherType() + " "
                    + request.getAttribute("listener-user") + " "
                    + request.getAttribute("filter-user") + " " + identity(request));
        }
    }

    @WebServlet(name = "writers", urlPatterns = {"/writers/*", "*.write"})
    @ServletSecurity(value = @HttpConstraint(rolesAllowed = "writer"),
            httpMethodConstraints = {
                @HttpMethodConstraint("POST"),
                @HttpMethodConstraint(value = "PUT", rolesAllowed = {"writer", "reader"})
            })
    public static final class Writers extends Endpoint {}

    @WebServlet(name = "authenticated", urlPatterns = "/authenticated")
    @ServletSecurity(@HttpConstraint(rolesAllowed = "**"))
    public static final class Authenticated extends Endpoint {}

    @WebServlet(name = "open", urlPatterns = "/open")
    public static final class Open extends Endpoint {}

    @WebServlet(name = "error", urlPatterns = "/error")
    public static final class ErrorPage extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(
                    request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE) + " "
                    + request.getDispatcherType() + " "
                    + request.getAttribute("listener-user") + " "
                    + request.getAttribute("filter-user") + " " + identity(request));
        }
    }

    @WebFilter(urlPatterns = "/*")
    public static final class Before implements Filter {
        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            request.setAttribute("filter-user", String.valueOf(((HttpServletRequest) request).getRemoteUser()));
            chain.doFilter(request, response);
        }
    }

    @WebListener
    public static final class Listen implements ServletRequestListener {
        @Override
        public void requestInitialized(ServletRequestEvent event) {
            HttpServletRequest request = (HttpServletRequest) event.getServletRequest();
            request.setAttribute("listener-user", String.valueOf(request.getRemoteUser()));
        }
    }
}
