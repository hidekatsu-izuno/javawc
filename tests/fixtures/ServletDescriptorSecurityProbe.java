import java.io.IOException;

import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.annotation.HttpConstraint;
import jakarta.servlet.annotation.ServletSecurity;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletDescriptorSecurityProbe {
    @WebServlet(name = "ordinary", urlPatterns = {
        "/open", "/verbs/*", "/combine/*", "/auth/*", "/nested/*", "/default-exempt"
    })
    public static class Endpoint extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(request.getHttpServletMapping().getServletName() + " "
                    + request.getMethod() + " " + request.getAuthType() + " "
                    + request.getRemoteUser() + " " + request.isUserInRole("writer"));
        }
    }

    @WebServlet(name = "annotated", urlPatterns = {"/annotation-kept", "/annotation-replaced"})
    @ServletSecurity(@HttpConstraint(ServletSecurity.EmptyRoleSemantic.DENY))
    public static final class Annotated extends Endpoint {}

    @WebServlet(name = "error", urlPatterns = "/report")
    public static final class Report extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(
                    request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE) + " "
                    + request.getAttribute(RequestDispatcher.ERROR_REQUEST_URI) + " "
                    + request.getDispatcherType() + " " + request.getAuthType() + " "
                    + request.getRemoteUser());
        }
    }
}
