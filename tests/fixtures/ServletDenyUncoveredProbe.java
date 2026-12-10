import java.io.IOException;

import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.annotation.HttpConstraint;
import jakarta.servlet.annotation.HttpMethodConstraint;
import jakarta.servlet.annotation.ServletSecurity;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletDenyUncoveredProbe {
    @WebServlet(name = "ordinary", urlPatterns = {
        "/open", "/listed/*", "/omitted/*", "/all/*", "/tree/*", "/tree/branch/*"
    })
    public static class Endpoint extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(request.getMethod() + " " + request.getAuthType()
                    + " " + request.getRemoteUser());
        }
    }

    @WebServlet(name = "partial", urlPatterns = {"/partial", "/shadow"})
    @ServletSecurity(httpMethodConstraints = {
        @HttpMethodConstraint(value = "GET", rolesAllowed = "writer"),
        @HttpMethodConstraint("POST")
    })
    public static final class Partial extends Endpoint {}

    @WebServlet(name = "covered", urlPatterns = "/covered")
    @ServletSecurity(value = @HttpConstraint(rolesAllowed = "writer"),
            httpMethodConstraints = @HttpMethodConstraint("PUT"))
    public static final class Covered extends Endpoint {}

    @WebServlet(name = "defaults", urlPatterns = "/defaults")
    @ServletSecurity(httpMethodConstraints = @HttpMethodConstraint("GET"))
    public static final class Defaults extends Endpoint {}

    @WebServlet(name = "report", urlPatterns = "/report")
    public static final class Report extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(
                    request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE) + " "
                    + request.getAttribute(RequestDispatcher.ERROR_REQUEST_URI) + " "
                    + request.getAuthType() + " " + request.getRemoteUser());
        }
    }
}
