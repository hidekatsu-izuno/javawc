import java.io.IOException;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.List;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletMapping;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(name = "attributes", urlPatterns = {
        "/start/*", "/hop", "/last", "/include/*", "/nested", "/async-target/*"
}, asyncSupported = true)
public class ServletDispatchAttributeProbe extends HttpServlet {
    private static final String MARKER = "fixture.marker";
    private static final String INCLUDE_URI = "jakarta.servlet.include.request_uri";
    private static final String[] SCOPES = {"forward", "include", "async"};
    private static final String[] FIELDS = {
        "request_uri", "context_path", "servlet_path", "path_info", "query_string", "mapping"
    };

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        switch (request.getDispatcherType()) {
        case REQUEST:
            request.setAttribute(MARKER, "日本語");
            switch (request.getPathInfo()) {
            case "/chain":
                request.getRequestDispatcher("/hop?middle=1").forward(request, response);
                return;
            case "/include":
                Enumeration<String> initial = request.getAttributeNames();
                request.getRequestDispatcher("/nested").include(request, response);
                if (names(initial).contains(INCLUDE_URI)) {
                    throw new ServletException("include modified an earlier enumeration");
                }
                snapshot("after-include", request, response);
                return;
            case "/named":
                getServletContext().getNamedDispatcher("attributes").forward(request, response);
                return;
            case "/async":
                request.startAsync().dispatch("/async-target/final?target=1");
                return;
            case "/collision":
                request.setAttribute(INCLUDE_URI, "application-value");
                request.getRequestDispatcher("/nested").include(request, response);
                snapshot("after-collision", request, response);
                return;
            default:
                snapshot("direct", request, response);
                return;
            }
        case FORWARD:
            switch (request.getServletPath()) {
            case "/hop":
                request.getRequestDispatcher("/last?target=2").forward(request, response);
                return;
            case "/last":
                snapshot("forward", request, response);
                request.getRequestDispatcher("/include/one?include=1").include(request, response);
                snapshot("after-nested-includes", request, response);
                return;
            default:
                snapshot("named-forward", request, response);
                return;
            }
        case INCLUDE:
            String target = (String) request.getAttribute(INCLUDE_URI);
            if ("/include/one".equals(target)) {
                snapshot("include", request, response);
                request.getRequestDispatcher("/nested").include(request, response);
                getServletContext().getNamedDispatcher("attributes").include(request, response);
                snapshot("restored-include", request, response);
            } else {
                snapshot(target == null ? "named-include" : "nested-include", request, response);
            }
            return;
        case ASYNC:
            snapshot("async", request, response);
            return;
        default:
            throw new ServletException("unexpected dispatcher " + request.getDispatcherType());
        }
    }

    private static void snapshot(String label, HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        List<String> names = names(request.getAttributeNames());
        if (occurrences(names, MARKER) != 1
                || !"日本語".equals(request.getAttribute(MARKER))) {
            throw new ServletException("application attribute was lost");
        }
        StringBuilder result = new StringBuilder(label);
        for (String scope : SCOPES) {
            for (String field : FIELDS) {
                String name = "jakarta.servlet." + scope + "." + field;
                Object value = request.getAttribute(name);
                int expected = value == null ? 0 : 1;
                if (occurrences(names, name) != expected) {
                    throw new ServletException("unexpected enumeration for " + name);
                }
                if (value instanceof HttpServletMapping) {
                    value = ((HttpServletMapping) value).getPattern();
                }
                if (value != null) {
                    result.append('|').append(scope).append('.').append(field).append('=').append(value);
                }
            }
        }
        response.getWriter().println(result.toString());
    }

    private static List<String> names(Enumeration<String> names) {
        List<String> result = new ArrayList<>();
        while (names.hasMoreElements()) {
            result.add(names.nextElement());
        }
        return result;
    }

    private static int occurrences(List<String> names, String target) {
        int count = 0;
        for (String name : names) {
            if (target.equals(name)) {
                count++;
            }
        }
        return count;
    }
}
