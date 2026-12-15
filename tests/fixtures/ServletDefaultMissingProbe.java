import java.io.FileNotFoundException;
import java.io.IOException;

import jakarta.servlet.DispatcherType;
import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpFilter;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;

@WebServlet(urlPatterns = {"/forward", "/include", "/include-dir", "/plain-error"})
public final class ServletDefaultMissingProbe extends HttpServlet {
    @WebFilter(urlPatterns = {"/assets/*", "/plain/*"}, dispatcherTypes = {
        DispatcherType.REQUEST, DispatcherType.FORWARD, DispatcherType.INCLUDE
    })
    public static final class AssetFilter extends HttpFilter {
        @Override
        protected void doFilter(HttpServletRequest request, HttpServletResponse response,
                FilterChain chain) throws IOException, ServletException {
            if (request.getDispatcherType() == DispatcherType.INCLUDE) {
                request.setAttribute("filtered.include", request.getAttribute("jakarta.servlet.include.request_uri"));
                chain.doFilter(request, response);
            } else if (request.getServletPath().equals("/assets/virtual")) {
                response.getWriter().print("filter provided a resource");
            } else if (request.getServletPath().startsWith("/assets/")) {
                response.setHeader("X-Static", request.getDispatcherType().toString());
                if (request.getServletPath().equals("/assets/writer.txt")) {
                    response.setCharacterEncoding("UTF-8");
                    response.getWriter();
                }
                chain.doFilter(request, new HttpServletResponseWrapper(response) {
                    @Override
                    public void sendError(int status, String message) throws IOException {
                        if (status == 404) {
                            setStatus(410);
                            getWriter().print(getStatus() + " " + message);
                            return;
                        }
                        super.sendError(status, message);
                    }
                });
            } else {
                response.setHeader("X-Static", request.getDispatcherType().toString());
                chain.doFilter(request, response);
            }
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        switch (request.getServletPath()) {
            case "/forward":
                response.getWriter().print("discarded");
                request.getRequestDispatcher("/assets/missing.txt").forward(request, response);
                break;
            case "/include":
            case "/include-dir":
                response.getWriter().print("start ");
                String path = request.getServletPath().equals("/include-dir")
                        ? "/assets/" : "/assets/missing.txt";
                try {
                    request.getRequestDispatcher(path).include(request, response);
                } catch (FileNotFoundException expected) {
                    response.getWriter().print(expected.getMessage() + " ");
                }
                response.getWriter().print(request.getAttribute("filtered.include") + " "
                        + request.getDispatcherType());
                break;
            default:
                response.getWriter().print(request.getAttribute("jakarta.servlet.error.request_uri")
                        + " " + request.getAttribute("jakarta.servlet.error.servlet_name"));
        }
    }
}
