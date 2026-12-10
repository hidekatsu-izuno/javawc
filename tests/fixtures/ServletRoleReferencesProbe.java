import java.io.IOException;

import jakarta.servlet.AsyncContext;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletRoleReferencesProbe extends HttpServlet {
    private void print(String marker, HttpServletRequest original, HttpServletResponse response)
            throws IOException {
        HttpServletRequest request = new HttpServletRequestWrapper(original) {
            @Override
            public boolean isUserInRole(String name) {
                return "wrapper".equals(name) || super.isUserInRole(name);
            }
        };
        response.getWriter().println(getServletName() + " " + marker
                + " " + request.getAuthType() + " " + request.getRemoteUser()
                + " " + request.isUserInRole("operator")
                + " " + request.isUserInRole("writer")
                + " " + request.isUserInRole("reader")
                + " " + request.isUserInRole("missing")
                + " " + request.isUserInRole("link-to-operator")
                + " " + request.isUserInRole("*")
                + " " + request.isUserInRole("**")
                + " " + request.isUserInRole("star")
                + " " + request.isUserInRole(null)
                + " " + request.isUserInRole("wrapper"));
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        String mode = request.getParameter("mode");
        if ("report".equals(getServletName())) {
            print(String.valueOf(request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE)),
                    request, response);
            return;
        }
        if ("manual".equals(getServletName())) {
            print("before", request, response);
            if ("authenticate".equals(mode)) {
                if (!request.authenticate(response)) return;
            } else {
                String user = "reader".equals(mode) ? "bob" : "alice";
                request.login(user, user.equals("bob") ? "böb-pass" : "test-pass");
            }
            print("login", request, response);
            request.logout();
            print("logout", request, response);
            return;
        }
        if ("second".equals(getServletName()) && mode != null && mode.startsWith("task-")) {
            AsyncContext context = "task-original".equals(mode)
                    ? request.startAsync() : request.startAsync(request, response);
            context.start(() -> {
                try {
                    print("async-task", (HttpServletRequest) context.getRequest(),
                            (HttpServletResponse) context.getResponse());
                } catch (IOException failure) {
                    throw new Error(failure);
                } finally {
                    context.complete();
                }
            });
            return;
        }
        if ("first".equals(getServletName()) && mode != null) {
            switch (mode) {
                case "forward":
                case "named-forward":
                    dispatcher(mode).forward(request, response);
                    return;
                case "include":
                case "named-include":
                    print("before", request, response);
                    dispatcher(mode).include(request, response);
                    print("after", request, response);
                    return;
                case "error":
                    response.sendError(500);
                    return;
                case "async":
                    request.startAsync().dispatch("/second");
                    return;
                case "task-original":
                case "task-supplied":
                    dispatcher(mode).forward(request, response);
                    return;
                default:
                    break;
            }
        }
        print(request.getDispatcherType().name(), request, response);
    }

    private RequestDispatcher dispatcher(String mode) {
        return mode.startsWith("named-") ? getServletContext().getNamedDispatcher("second")
                : getServletContext().getRequestDispatcher("/second");
    }
}
