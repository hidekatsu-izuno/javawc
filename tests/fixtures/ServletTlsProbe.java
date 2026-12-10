import java.io.IOException;

import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletConnection;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletTlsProbe {
    @WebServlet(name = "tls", urlPatterns = {
        "/open", "/secured/*", "/private", "/blocked", "/authenticate"
    })
    public static final class Endpoint extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException, jakarta.servlet.ServletException {
            request = new HttpServletRequestWrapper(request);
            if (request.getRequestURI().equals("/authenticate") && !request.authenticate(response)) {
                return;
            }
            ServletConnection connection = request.getServletConnection();
            response.getWriter().println("request=" + request.getScheme() + " " + request.isSecure()
                    + " " + request.getProtocol() + " " + request.getLocalName()
                    + " " + request.getServerPort() + " " + request.getRequestURL());
            response.getWriter().println("connection=" + connection.getProtocol() + " "
                    + connection.isSecure() + " " + (!connection.getConnectionId().isEmpty())
                    + " " + connection.getProtocolConnectionId().isEmpty()
                    + " " + request.getProtocolRequestId());
            response.getWriter().println("identity=" + request.getAuthType() + " "
                    + request.getRemoteUser() + " " + request.isUserInRole("writer"));

            if ("session".equals(request.getQueryString())) {
                request.getSession();
                String same = request.getRequestURL().toString();
                String other = (request.isSecure() ? "http" : "https") + same.substring(same.indexOf(':'));
                response.getWriter().println("session=" + response.encodeURL(same).contains(";jsessionid=")
                        + " " + response.encodeURL(other).contains(";jsessionid="));
            }
        }
    }

    @WebServlet(name = "tlsError", urlPatterns = "/report")
    public static final class Report extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println("error=" + request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE)
                    + " " + request.getScheme() + " " + request.isSecure());
        }
    }
}
