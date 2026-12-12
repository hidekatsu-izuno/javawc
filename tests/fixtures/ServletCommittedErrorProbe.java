import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;

import jakarta.servlet.DispatcherType;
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
import jakarta.servlet.http.HttpServletResponse;

public final class ServletCommittedErrorProbe {
    @WebServlet(name = "start", urlPatterns = {"/servlet/*", "/filter/*", "/status/*", "/ok"})
    public static final class Start extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            String uri = request.getRequestURI();
            if ("/ok".equals(uri)) {
                response.getWriter().write("ok\n");
                return;
            }
            if (uri.endsWith("/empty") || uri.endsWith("/explicit-zero")) {
                if (uri.endsWith("/explicit-zero")) response.setContentLength(0);
                return;
            }
            if (uri.startsWith("/status/")) {
                response.setStatus(Integer.parseInt(request.getPathInfo().substring(1)));
                response.getWriter().write("status");
                return;
            }
            int status = uri.endsWith("/already-error") ? 500
                    : uri.endsWith("/precommit-error") ? 409 : 202;
            response.setStatus(status);
            response.setHeader("X-Original", "yes");
            response.setContentType("text/plain;charset=UTF-8");
            if (uri.endsWith("/precommit-empty")) {
                throw new IllegalStateException("empty");
            }
            if (uri.endsWith("/precommit/status/page-throw")) {
                response.sendError(409, "code");
                return;
            }
            if (uri.endsWith("/precommit-sent-error") || uri.endsWith("/precommit-send-only")) {
                append(response, uri, "discard\n");
                response.sendError(409, "explicit");
                if (uri.endsWith("/precommit-send-only")) {
                    return;
                }
                throw new IllegalStateException("later");
            }
            if (uri.endsWith("/fixed")) {
                response.setContentLength(512);
            }
            request.setAttribute("originalOutput", usesStream(uri)
                    ? response.getOutputStream() : response.getWriter());
            append(response, uri, "before\n");
            if (!uri.startsWith("/servlet/precommit")) {
                response.flushBuffer();
            }
            if (uri.endsWith("/closed")) {
                response.getWriter().close();
            } else {
                append(response, uri, "after\n");
            }
            if (uri.startsWith("/servlet/")) {
                throw new IllegalStateException("servlet");
            }
        }
    }

    @WebFilter(filterName = "thrower", urlPatterns = "/filter/*")
    public static final class Thrower implements Filter {
        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
            throw new IllegalStateException("filter");
        }
    }

    @WebFilter(filterName = "dispatch", urlPatterns = "/report",
            dispatcherTypes = {DispatcherType.ERROR, DispatcherType.INCLUDE})
    public static final class PageFilter implements Filter {
        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            HttpServletRequest httpRequest = (HttpServletRequest) request;
            String uri = (String) httpRequest.getAttribute(RequestDispatcher.ERROR_REQUEST_URI);
            append((HttpServletResponse) response, uri == null ? httpRequest.getRequestURI() : uri,
                    "filter:" + httpRequest.getDispatcherType() + "\n");
            chain.doFilter(request, response);
        }
    }

    @WebServlet(name = "report", urlPatterns = "/report")
    public static final class Report extends HttpServlet {
        @Override
        protected void service(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            String uri = (String) request.getAttribute(RequestDispatcher.ERROR_REQUEST_URI);
            response.setHeader("X-Page", "yes");
            response.setStatus(418);
            if (uri.endsWith("/page-throw-empty")) {
                response.resetBuffer();
                throw new IllegalArgumentException("empty");
            }
            boolean committed = response.isCommitted();
            Object output = usesStream(uri) ? response.getOutputStream() : response.getWriter();
            append(response, uri, "page:" + request.getDispatcherType() + ":"
                    + request.getMethod() + ":" + request.getRequestURI() + ":"
                    + request.getAttribute(RequestDispatcher.INCLUDE_REQUEST_URI) + ":"
                    + request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE) + ":"
                    + request.getAttribute(RequestDispatcher.ERROR_SERVLET_NAME) + ":"
                    + request.getAttribute(RequestDispatcher.ERROR_METHOD) + ":"
                    + request.getAttribute(RequestDispatcher.ERROR_QUERY_STRING) + ":"
                    + request.getAttribute(RequestDispatcher.ERROR_MESSAGE) + ":"
                    + request.getAttribute(RequestDispatcher.ERROR_EXCEPTION_TYPE) + ":"
                    + committed + ":"
                    + (committed ? output == request.getAttribute("originalOutput") : "new") + "\n");
            if (uri.endsWith("/page-throw")) {
                throw new IllegalArgumentException("report");
            }
            response.flushBuffer();
        }
    }

    private static void append(HttpServletResponse response, String uri, String text)
            throws IOException {
        if (usesStream(uri)) {
            response.getOutputStream().write(text.getBytes(StandardCharsets.UTF_8));
        } else {
            PrintWriter writer = response.getWriter();
            writer.write(text);
        }
    }

    private static boolean usesStream(String uri) {
        return uri.endsWith("/stream") || uri.endsWith("/precommit-stream");
    }
}
