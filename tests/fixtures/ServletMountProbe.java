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
        ServletContext ctx = getServletContext();
        out.println(startup + "|" + ctx.getContextPath() + "|" + req.getContextPath());
        out.println(req.getDispatcherType() + " " + req.getRequestURI() + " " + req.getQueryString());
        out.println(req.getServletPath() + " " + req.getPathInfo());
        out.println(req.getRequestURL().toString().endsWith(req.getRequestURI()));
        for (String scope : new String[]{"include", "forward", "async"}) {
            String prefix = "jakarta.servlet." + scope;
            out.println(req.getAttribute(prefix + ".request_uri") + " " + req.getAttribute(prefix + ".context_path"));
        }
        if (req.getDispatcherType() == DispatcherType.ERROR) {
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
