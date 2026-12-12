import java.io.IOException;
import java.io.PrintWriter;
import jakarta.servlet.*;
import jakarta.servlet.http.*;

public final class ServletFilterBaseProbe {
    public static final class Outer extends GenericFilter {
        private String configuration;
        private int starts;

        @Override
        public void init() {
            starts++;
            String key = getInitParameterNames().nextElement();
            configuration = getFilterName() + "/" + key + "/" + getInitParameter(key);
        }

        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            response.setContentType("text/plain");
            PrintWriter out = response.getWriter();
            out.println(configuration + "/" + starts);
            out.println(getFilterConfig().getServletContext() == request.getServletContext());
            chain.doFilter(request, response);
            out.println("outer end");
        }
    }

    public static final class Inner extends HttpFilter {
        private int starts;
        private int configReads;
        @Override public FilterConfig getFilterConfig() {
            configReads++;
            return super.getFilterConfig();
        }
        @Override public void init() { starts++; }

        @Override
        protected void doFilter(HttpServletRequest request, HttpServletResponse response,
                                FilterChain chain) throws IOException, ServletException {
            PrintWriter out = response.getWriter();
            int before = configReads;
            out.println(getFilterName() + "/" + starts + "/" + request.getMethod());
            out.println(getServletContext() == request.getServletContext());
            out.println(getInitParameter("missing") == null);
            out.println("config reads=" + (configReads - before));
            if (request.getRequestURI().endsWith("/stop")) {
                response.setStatus(202);
                return;
            }
            super.doFilter(request, response, chain);
            out.println("inner end");
        }
    }

    public static final class Pass extends HttpFilter {}

    public static final class NullService extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println("null request=" + (request == null));
        }
    }

    public static final class Endpoint extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException, ServletException {
            if (request.getRequestURI().equals("/ok")) {
                response.getWriter().write("ok\n");
                return;
            }
            PrintWriter out = response.getWriter();
            out.println("endpoint");
            if (request.getRequestURI().endsWith("/invalid")) {
                ServletRequest plainRequest = new ServletRequestWrapper(request) {
                    @Override public String toString() { return "plain request"; }
                };
                ServletResponse plainResponse = new ServletResponseWrapper(response) {
                    @Override public String toString() { return "plain response"; }
                };
                Filter filter = new Pass();
                try { filter.doFilter(plainRequest, response, null); }
                catch (ServletException e) { out.println(e.getMessage()); }
                try { filter.doFilter(request, plainResponse, null); }
                catch (ServletException e) { out.println(e.getMessage()); }
                Servlet acceptsNull = new NullService();
                acceptsNull.service(null, response);
                Servlet servlet = this;
                try { servlet.service(plainRequest, response); }
                catch (ServletException e) { out.println(e.getMessage()); }
                try { servlet.service(request, plainResponse); }
                catch (ServletException e) { out.println(e.getMessage()); }
                try { filter.doFilter(null, response, null); }
                catch (ServletException e) { out.println(e.getMessage()); }
                try { filter.doFilter(request, null, null); }
                catch (ServletException e) { out.println(e.getMessage()); }
            }
        }
    }
}
