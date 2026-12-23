import jakarta.servlet.*;
import jakarta.servlet.http.*;
import java.io.*;

public class ServletMountProbe extends HttpServlet {
    private String startup;

    public void init() {
        startup = getServletContext().getContextPath();
    }

    protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException, ServletException {
        res.setContentType("text/plain;charset=UTF-8");
        String path = req.getPathInfo();
        if (req.getDispatcherType() == DispatcherType.REQUEST) {
            req.setAttribute("initialMapping", req.getHttpServletMapping());
        }
        if (path != null && path.endsWith("/relative") && req.getDispatcherType() == DispatcherType.REQUEST) {
            req.getRequestDispatcher("result?from=relative").forward(req, res);
            return;
        }
        if ("/dir/outer".equals(path)) {
            String included = (String) req.getAttribute(RequestDispatcher.INCLUDE_PATH_INFO);
            if (included == null) {
                req.getRequestDispatcher("/other/%73ub;v=2/inner?from=first").include(req, res);
                return;
            }
            if (included.endsWith("/inner")) {
                Object before = req.getAttribute(RequestDispatcher.INCLUDE_MAPPING);
                req.getRequestDispatcher("result?from=second").include(req, res);
                res.getWriter().println("same include " + (before == req.getAttribute(RequestDispatcher.INCLUDE_MAPPING)));
                res.getWriter().println("restored " + req.getAttribute(RequestDispatcher.INCLUDE_REQUEST_URI));
                return;
            }
        }
        if ("/forward".equals(path)) {
            req.getRequestDispatcher("result?from=forward").forward(req, res);
            return;
        }
        if ("/include".equals(path) && req.getDispatcherType() == DispatcherType.REQUEST) {
            req.getRequestDispatcher("/api/result?from=include").include(req, res);
            return;
        }
        if ("/async".equals(path) && req.getDispatcherType() == DispatcherType.REQUEST) {
            req.startAsync().dispatch("/api/result?from=async");
            return;
        }
        if ("/resume".equals(path) && req.getDispatcherType() == DispatcherType.REQUEST) {
            req.startAsync().dispatch();
            return;
        }
        if ("/fail".equals(path)) {
            res.sendError(409);
            return;
        }
        if ("/redirect".equals(path)) {
            res.sendRedirect("next");
            return;
        }
        PrintWriter out = res.getWriter();
        Object initial = req.getAttribute("initialMapping");
        HttpServletMapping current = req.getHttpServletMapping();
        out.println("current " + current.getPattern() + " " + current.getMatchValue() + " "
                + (current == req.getHttpServletMapping()) + " " + (current == initial));
        ServletContext ctx = getServletContext();
        out.println(startup + "|" + ctx.getContextPath() + "|" + req.getContextPath());
        out.println(req.getDispatcherType() + " " + req.getRequestURI() + " " + req.getQueryString());
        out.println(req.getServletPath() + " " + req.getPathInfo());
        out.println(req.getRequestURL().toString().endsWith(req.getRequestURI()));
        java.util.List<String> names = java.util.Collections.list(req.getAttributeNames());
        for (String scope : new String[]{"include", "forward", "async"}) {
            String prefix = "jakarta.servlet." + scope;
            for (String field : new String[]{"request_uri", "context_path", "servlet_path",
                    "path_info", "query_string", "mapping"}) {
                String key = prefix + "." + field;
                int count = java.util.Collections.frequency(names, key);
                if (count != (req.getAttribute(key) == null ? 0 : 1)) {
                    out.println("unexpected attribute count " + key + " " + count);
                }
            }
            HttpServletMapping mapping = (HttpServletMapping) req.getAttribute(prefix + ".mapping");
            if (mapping != null) {
                out.println(scope + " " + mapping.getPattern() + " " + mapping.getMatchValue() + " "
                        + (mapping == req.getAttribute(prefix + ".mapping")) + " " + (mapping == initial));
            }
            out.println(req.getAttribute(prefix + ".request_uri") + " " + req.getAttribute(prefix + ".context_path"));
        }
        if (req.getDispatcherType() == DispatcherType.ERROR) {
            for (String field : new String[]{"status_code", "message", "request_uri", "servlet_name"}) {
                String key = "jakarta.servlet.error." + field;
                if (java.util.Collections.frequency(names, key) != (req.getAttribute(key) == null ? 0 : 1)) {
                    out.println("unexpected error attribute " + key);
                }
            }
            out.println("source " + req.getAttribute(RequestDispatcher.ERROR_REQUEST_URI));
        }
        if ("/session".equals(path)) {
            req.getSession();
            for (String link : new String[]{"next", req.getContextPath() + "/api/item", "/outside"}) {
                out.println(link + " " + res.encodeURL(link).contains(";jsessionid="));
            }
            for (String name : new String[]{"/", ctx.getContextPath(), ctx.getContextPath() + "/api", "/other"}) {
                out.println(name + " " + (ctx.getContext(name) == ctx));
            }
        }
    }
}
