import java.io.IOException;
import java.security.Principal;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.HttpConstraint;
import jakarta.servlet.annotation.ServletSecurity;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.annotation.WebListener;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import jakarta.servlet.http.HttpSessionIdListener;
import jakarta.servlet.http.HttpSessionEvent;

public final class ServletProgrammaticAuthProbe {
    @WebServlet(urlPatterns = "/spot")
    @ServletSecurity(@HttpConstraint(rolesAllowed = "writer"))
    public static final class Protected extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            var session = request.getSession(false);
            Object rotated = session == null ? null : session.getAttribute("rotated");
            response.getWriter().println(request.getAuthType() + " " + request.getRemoteUser()
                    + " " + request.isUserInRole("writer") + " " + rotated);
        }
    }

    @WebServlet(urlPatterns = "/challenge")
    public static final class Challenge extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println("auth challenge " + request.getRemoteUser());
        }
    }

    @WebListener
    public static final class IdListener implements HttpSessionIdListener {
        public void sessionIdChanged(HttpSessionEvent event, String oldId) {
            event.getSession().setAttribute("rotated", oldId.equals(event.getSession().getId()) ? "no" : "yes");
        }
    }

    @WebServlet(urlPatterns = "/manual")
    public static final class Endpoint extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest raw, HttpServletResponse response)
                throws ServletException, IOException {
            HttpServletRequest request = new HttpServletRequestWrapper(raw);
            String test = request.getParameter("case");
            String report;
            switch (test) {
                case "session":
                    request.getSession();
                    report = "session";
                    break;
                case "read":
                    report = request.getSession(false) == null ? "no-session" :
                        String.valueOf(request.getSession(false).getAttribute("rotated"));
                    break;
                case "login":
                    Principal before = request.getUserPrincipal();
                    String beforeId = request.getRequestedSessionId();
                    request.login("alice", "test-pass");
                    report = "login:" + (before == null) + ":" + (request.getUserPrincipal() == raw.getUserPrincipal())
                        + ":" + (request.getSession(false) != null) + ":"
                        + (beforeId == null ? "no-id" : beforeId.equals(request.getSession(false).getId()));
                    try {
                        request.login("bob", "böb-pass");
                        report += ":unexpected";
                    } catch (ServletException expected) {
                        report += ":" + expected.getMessage();
                    }
                    break;
                case "bad":
                    try {
                        request.login("alice", "invalid");
                        report = "unexpected";
                    } catch (ServletException expected) {
                        report = expected.getMessage();
                    }
                    break;
                case "null":
                    try {
                        request.login(null, "invalid");
                        report = "unexpected";
                    } catch (ServletException expected) {
                        report = expected.getMessage();
                    }
                    break;
                case "already-invalid":
                    request.login("alice", "test-pass");
                    try {
                        request.login("\ud800", "invalid");
                        report = "unexpected";
                    } catch (ServletException expected) {
                        report = expected.getMessage();
                    }
                    break;
                case "logout":
                    Principal current = request.getUserPrincipal();
                    request.logout();
                    report = current == null ? "anonymous" : "was:" + current.getName();
                    break;
                case "rotate":
                    request.getSession();
                    if (!request.authenticate(response)) return;
                    report = String.valueOf(request.getSession(false).getAttribute("rotated"));
                    break;
                case "auth":
                    if (!request.authenticate(new HttpServletResponseWrapper(response) {
                        @Override
                        public void setHeader(String name, String value) {
                            super.setHeader("X-Wrapper-Header", name);
                            super.setHeader(name, value);
                        }
                        @Override
                        public void sendError(int code) throws IOException {
                            super.setHeader("X-Wrapper-Senderror", "true");
                            super.sendError(code);
                        }
                    })) return;
                    report = "auth";
                    break;
                case "committed":
                    try {
                        request.authenticate(new HttpServletResponseWrapper(response) {
                            @Override public boolean isCommitted() { return true; }
                        });
                        report = "unexpected";
                    } catch (IllegalStateException expected) {
                        report = expected.getMessage();
                    }
                    break;
                default:
                    throw new AssertionError(test);
            }
            Principal principal = request.getUserPrincipal();
            response.getWriter().println(report + " " + request.getAuthType() + " " + request.getRemoteUser()
                + " " + (principal == null ? null : principal.getName()) + " " + request.isUserInRole("writer"));
        }
    }
}
