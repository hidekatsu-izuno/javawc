import java.io.IOException;

import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletTransportProbe {
    @WebServlet(name = "ordinary", urlPatterns = {
        "/open", "/secret/*", "/integral", "/combined", "/role", "/role-denied", "/prefixed/*"
    })
    public static final class Endpoint extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(request.getMethod() + " " + request.getScheme()
                    + " " + request.isSecure() + " " + request.getAuthType()
                    + " " + request.getRemoteUser());
        }
    }

    @WebServlet(name = "error", urlPatterns = "/report")
    public static final class Report extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println(
                    request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE) + " "
                    + request.getAttribute(RequestDispatcher.ERROR_REQUEST_URI) + " "
                    + request.getAttribute(RequestDispatcher.ERROR_MESSAGE) + " "
                    + request.getScheme() + " " + request.isSecure() + " "
                    + request.getAuthType() + " " + request.getRemoteUser());
        }
    }
}
