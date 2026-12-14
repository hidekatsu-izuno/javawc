import java.io.IOException;

import jakarta.servlet.DispatcherType;
import jakarta.servlet.FilterChain;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpFilter;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;

@WebServlet(name = "driver", urlPatterns = {"/start/*", "/error"}, asyncSupported = true)
public final class ServletDefaultRedispatchProbe extends HttpServlet {
    @WebFilter(urlPatterns = "/target/*", dispatcherTypes = DispatcherType.ASYNC, asyncSupported = true)
    public static final class AsyncFilter extends HttpFilter {
        @Override
        protected void doFilter(HttpServletRequest request, HttpServletResponse response,
                FilterChain chain) throws IOException, ServletException {
            response.setHeader("X-Static", request.getDispatcherType() + " "
                    + request.getHttpServletMapping().getServletName() + " " + request.isAsyncSupported()
                    + " " + request.getRequestURI() + "?" + request.getQueryString());
            chain.doFilter(request, new HttpServletResponseWrapper(response) {
                @Override
                public void sendError(int status, String message) throws IOException {
                    if (request.getServletPath().equals("/target/wrapped")) {
                        setStatus(410);
                        getWriter().print(status + " " + message);
                    } else {
                        super.sendError(status, message);
                    }
                }
            });
        }
    }

    @WebFilter(urlPatterns = "/report/*", dispatcherTypes = DispatcherType.ERROR)
    public static final class ErrorFilter extends HttpFilter {
        @Override
        protected void doFilter(HttpServletRequest request, HttpServletResponse response,
                FilterChain chain) throws IOException, ServletException {
            response.setHeader("X-Error", request.getDispatcherType() + " " + request.getRequestURI()
                    + " " + request.getHttpServletMapping().getServletName());
            if (request.getServletPath().equals("/report/render")) {
                report(request, response);
            } else if (request.getServletPath().equals("/report/wrapper")) {
                chain.doFilter(request, new HttpServletResponseWrapper(response) {
                    @Override
                    public void sendError(int status) throws IOException {
                        getWriter().print("wrapped error " + status);
                    }

                    @Override
                    public void sendError(int status, String message) throws IOException {
                        getWriter().print("unexpected message " + status + " " + message);
                    }
                });
            } else {
                chain.doFilter(request, response);
            }
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        if (request.getServletPath().equals("/error")) {
            report(request, response);
            return;
        }
        switch (request.getPathInfo()) {
            case "/async-wrapped":
                request.startAsync().dispatch("/target/wrapped?stage=next");
                break;
            case "/async-missing":
                request.startAsync().dispatch("/target/missing?stage=next");
                break;
            case "/async-present":
                request.startAsync().dispatch("/target/present.txt");
                break;
            case "/async-error-filter":
                request.startAsync().dispatch("/start/error-filter?stage=next");
                break;
            case "/forward-missing":
                request.getRequestDispatcher("/target/missing?stage=next").forward(request, response);
                break;
            case "/error-filter":
                response.sendError(409, "requested error");
                break;
            case "/error-absent":
                response.sendError(403, "unavailable error page");
                break;
            case "/error-wrapper":
                response.sendError(412, "wrapped response");
                break;
            default:
                throw new IllegalArgumentException(request.getPathInfo());
        }
    }

    private static void report(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.getWriter().print(request.getAttribute(RequestDispatcher.ERROR_STATUS_CODE) + " "
                + request.getAttribute(RequestDispatcher.ERROR_REQUEST_URI) + "?"
                + request.getAttribute(RequestDispatcher.ERROR_QUERY_STRING) + " "
                + request.getAttribute(RequestDispatcher.ERROR_SERVLET_NAME) + " "
                + request.getAttribute(RequestDispatcher.ERROR_MESSAGE));
    }
}
