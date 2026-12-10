import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.MultipartConfig;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.Part;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.PrintWriter;
import java.util.Collection;

@WebServlet("/parts/*")
@MultipartConfig(maxRequestSize = 1024, maxFileSize = 512)
public final class ServletMultipartBodyProbe extends HttpServlet {
    private interface Access {
        Object read() throws IOException, ServletException;
    }

    private static String inspect(Access access) {
        try {
            return "ok:" + access.read();
        } catch (IllegalStateException error) {
            String detail = error.getMessage();
            if (detail != null && detail.endsWith(" has already been called for this request")) {
                return "IllegalStateException:" + detail;
            }
            return "IllegalStateException";
        } catch (ServletException error) {
            return "ServletException";
        } catch (IOException error) {
            return "IOException";
        }
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        String path = request.getPathInfo();
        if ("/reader-first".equals(path)) {
            BufferedReader reader = request.getReader();
            out.println("parts=" + inspect(() -> request.getParts().size()));
            out.println("part=" + inspect(() -> request.getPart("body")));
            out.println("params=" + request.getParameter("query") + ":" + request.getParameter("body"));
            out.println("first line=" + reader.readLine());
            return;
        }
        if ("/validation".equals(path)) {
            out.println("parts=" + inspect(() -> request.getParts().size()));
            out.println("reader=" + inspect(() -> request.getReader().readLine()));
            return;
        }
        if ("/param-first".equals(path)) {
            out.println("parameter=" + request.getParameter("body"));
        } else if ("/stream-first".equals(path)) {
            request.getInputStream();
        } else if ("/part-first".equals(path)) {
            out.println("absent part=" + request.getPart("missing"));
        }
        Collection<Part> parts = request.getParts();
        Part body = request.getPart("body");
        out.println("parts=" + parts.size() + ":" + (parts.iterator().next() == body)
                + ":" + body.getName() + ":" + body.getSize());
        out.println("params=" + request.getParameter("query") + ":" + request.getParameter("body"));
        out.println("reader=" + inspect(() -> request.getReader().readLine()));
        out.println("stream=" + inspect(() -> request.getInputStream().read()));
    }
}
