import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

public class ServletHttpMethodsProbe {
    public abstract static class Base extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.getWriter().print("get");
        }

        @Override
        protected void doPut(HttpServletRequest request, HttpServletResponse response) {
            response.setStatus(204);
        }
    }

    @WebServlet("/endpoint")
    public static class Endpoint extends Base {
        @Override
        protected void doPatch(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.getWriter().print(request.getMethod() + ":"
                    + new String(request.getInputStream().readAllBytes(), StandardCharsets.US_ASCII));
        }

        @Override
        protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.getWriter().print("post");
        }
    }

    @WebServlet("/options")
    public static class Options extends Endpoint {
        @Override
        protected void doOptions(HttpServletRequest request, HttpServletResponse response)
                throws IOException, ServletException {
            super.doOptions(request, response);
            response.setHeader("X-Options", "overridden");
        }
    }

    @WebServlet("/patch-only")
    public static class PatchOnly extends HttpServlet {
        @Override
        protected void doPatch(HttpServletRequest request, HttpServletResponse response)
                throws IOException, ServletException {
            if (request.getHeader("X-Defer") != null) {
                response.setHeader("Allow", "PROPFIND");
                super.doPatch(request, response);
            } else {
                response.getWriter().print("patch-only");
            }
        }
    }

    @WebServlet("/head-only")
    public static class HeadOnly extends HttpServlet {
        @Override
        protected void doHead(HttpServletRequest request, HttpServletResponse response) {
            response.setHeader("X-Head", "overridden");
        }
    }

    @WebServlet("/overload")
    public static class Overload extends HttpServlet {
        private static void doDelete() { }
    }

    @WebServlet("/problem")
    public static class Problem extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.getWriter().print(request.getAttribute(RequestDispatcher.ERROR_MESSAGE));
        }
    }

    @WebFilter("/endpoint")
    public static class RewriteMethod implements Filter {
        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            var http = (HttpServletRequest) request;
            if (http.getHeader("X-Rewrite-Method") == null) {
                chain.doFilter(request, response);
            } else {
                chain.doFilter(new HttpServletRequestWrapper(http) {
                    @Override
                    public String getMethod() { return "PATCH"; }
                }, response);
            }
        }
    }
}
