import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.security.Principal;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet({"/request-metadata", "/metadata-target"})
public class ServletRequestMetadataProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        show(request, response);
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        show(request, response);
    }

    private void show(HttpServletRequest original, HttpServletResponse response)
            throws IOException, ServletException {
        String mode = original.getQueryString();
        response.setContentType("text/plain;charset=UTF-8");
        if (original.getDispatcherType() == DispatcherType.REQUEST) {
            if ("include".equals(mode)) {
                original.getRequestDispatcher("/metadata-target").include(original, response);
                return;
            }
            if ("forward".equals(mode)) {
                original.getRequestDispatcher("/metadata-target").forward(original, response);
                return;
            }
        }

        HttpServletRequest request = "wrapped".equals(mode)
                ? new AdjustedRequest(original) : new HttpServletRequestWrapper(original);
        PrintWriter out = response.getWriter();
        out.println("before=" + fields(request));
        Principal caller = request.getUserPrincipal();
        out.println("auth=" + request.getAuthType() + ":" + request.getRemoteUser() + ":"
                + (caller != null ? caller.getName() : "null") + ":"
                + request.isUserInRole("fixture") + ":" + request.isUserInRole(null));
        if ("metadata-only".equals(mode)) {
            response.flushBuffer();
            return;
        }
        boolean trailers = "trailers".equals(mode);
        if (trailers) {
            out.println("trailer-ready=" + request.isTrailerFieldsReady());
        }
        byte[] payload = request.getInputStream().readAllBytes();
        out.println("payload=" + new String(payload, StandardCharsets.ISO_8859_1));
        out.println("after=" + fields(request));
        if (trailers) {
            out.println("trailer-ready=" + request.isTrailerFieldsReady()
                    + ":" + request.getTrailerFields().get("x-digest"));
        }
    }

    private static String fields(HttpServletRequest request) {
        return request.getContentLength() + ":" + request.getContentLengthLong() + ":"
                + request.getContentType() + ":" + request.getDispatcherType();
    }

    private static class AdjustedRequest extends HttpServletRequestWrapper {
        AdjustedRequest(HttpServletRequest request) {
            super(request);
        }

        @Override
        public int getContentLength() {
            return super.getContentLength() + 1;
        }

        @Override
        public boolean isUserInRole(String role) {
            return "fixture".equals(role);
        }
    }
}
