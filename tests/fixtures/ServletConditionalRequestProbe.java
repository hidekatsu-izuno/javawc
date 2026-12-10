import java.io.IOException;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;

@WebServlet("/conditional")
public class ServletConditionalRequestProbe extends HttpServlet {
    private static final long MODIFIED = 784111777987L;

    @Override
    protected long getLastModified(HttpServletRequest request) {
        return switch (mode(request)) {
            case "default" -> super.getLastModified(request);
            case "negative" -> -2000;
            default -> MODIFIED;
        };
    }

    @Override
    protected void service(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        String mode = mode(request);
        if (mode.equals("preset")) {
            response.setHeader("lAsT-mOdIfIeD", "already set");
        }
        if (mode.startsWith("request-")) {
            request = new DateRequest(request, mode);
        }
        if (mode.equals("response-hooks")) {
            response = new DateResponse(response);
        }
        try {
            super.service(request, response);
        } catch (IllegalStateException exception) {
            response.setStatus(409);
            response.getWriter().write(exception.getMessage());
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        response.setContentLength(7);
        response.setHeader("X-Handler", "get");
        if (request.getAttribute("date-hook") != null) {
            response.setHeader("X-Date-Hook", "request");
        }
        if (mode(request).equals("dates")) {
            response.setDateHeader("X-Replace", 1234);
            response.setDateHeader("X-Replace", -1);
            response.addDateHeader("X-Replace", 0);
            response.addDateHeader("X-Replace", Long.MAX_VALUE);
            response.setDateHeader("X-Earliest", Long.MIN_VALUE);
            response.setDateHeader(null, 0);
            response.addDateHeader("", 0);
            response.setHeader("X-Presence", response.containsHeader("Content-Length") + ":"
                    + response.containsHeader("content-type") + ":"
                    + response.containsHeader("x-replace") + ":" + response.containsHeader(null));
        }
        response.getWriter().write("payload");
    }

    @Override
    protected void doHead(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        if (mode(request).equals("head-custom")) {
            response.setHeader("X-Handler", "head");
            response.setContentLength(6);
        } else {
            super.doHead(request, response);
        }
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setHeader("X-Handler", "post");
        response.getWriter().write("posted");
    }

    private static String mode(HttpServletRequest request) {
        String query = request.getQueryString();
        return query != null ? query : "";
    }

    private static class DateRequest extends HttpServletRequestWrapper {
        private final String mode;

        DateRequest(HttpServletRequest request, String mode) {
            super(request);
            this.mode = mode;
        }

        @Override
        public long getDateHeader(String name) {
            setAttribute("date-hook", name);
            return switch (mode) {
                case "request-match" -> MODIFIED;
                case "request-invalid" -> throw new NumberFormatException("date");
                default -> throw new IllegalStateException("request wrapper failure");
            };
        }
    }

    private static class DateResponse extends HttpServletResponseWrapper {
        DateResponse(HttpServletResponse response) {
            super(response);
        }

        @Override
        public boolean containsHeader(String name) {
            setHeader("X-Contains-Hook", name);
            return super.containsHeader(name);
        }

        @Override
        public void setDateHeader(String name, long millis) {
            setHeader("X-Write-Hook", name);
            super.setDateHeader(name, millis);
        }
    }
}
