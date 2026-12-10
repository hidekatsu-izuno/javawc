import java.io.IOException;
import java.io.UnsupportedEncodingException;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet("/encoding/*")
public class ServletResponseEncodingProbe extends HttpServlet {
    private static String startup;

    public static class Startup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            var context = event.getServletContext();
            String descriptor = context.getResponseCharacterEncoding();
            if ("override".equals(context.getInitParameter("mode"))) {
                context.setResponseCharacterEncoding((String) null);
                String cleared = context.getResponseCharacterEncoding();
                context.setResponseCharacterEncoding("UTF8");
                String alias = context.getResponseCharacterEncoding();
                context.setResponseCharacterEncoding(StandardCharsets.UTF_8);
                startup = descriptor + ";" + cleared + ";" + alias + ";"
                        + context.getResponseCharacterEncoding();
            } else {
                startup = descriptor;
            }
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var context = request.getServletContext();
        String late;
        try {
            context.setResponseCharacterEncoding("ISO-8859-1");
            late = "accepted";
        } catch (IllegalStateException expected) {
            late = "rejected";
        }
        String initial = response.getCharacterEncoding();
        String notes = "";
        response.setContentType("text/plain");

        switch (request.getPathInfo()) {
        case "/type":
            response.setCharacterEncoding("UTF8");
            response.setContentType("text/plain;charset=windows-1252");
            break;
        case "/clear":
            response.setCharacterEncoding(StandardCharsets.ISO_8859_1);
            response.setCharacterEncoding((Charset) null);
            notes = response.getContentType();
            break;
        case "/type-clear":
            response.setContentType("text/html;charset=ISO-8859-1");
            response.setContentType(null);
            notes = String.valueOf(response.getContentType());
            response.setContentType("text/plain");
            break;
        case "/lock":
            response.setCharacterEncoding(StandardCharsets.ISO_8859_1);
            var writer = response.getWriter();
            response.setCharacterEncoding(StandardCharsets.UTF_8);
            response.setContentType("text/html;charset=UTF-8");
            notes = "same=" + (writer == response.getWriter());
            break;
        case "/reset-buffer":
            response.setCharacterEncoding(StandardCharsets.ISO_8859_1);
            response.getWriter().write("discarded");
            response.resetBuffer();
            response.setCharacterEncoding(StandardCharsets.US_ASCII);
            break;
        case "/reset":
            response.setCharacterEncoding(StandardCharsets.ISO_8859_1);
            response.reset();
            response.setContentType("text/plain");
            break;
        case "/reset-after-writer":
            response.setCharacterEncoding(StandardCharsets.ISO_8859_1);
            response.getWriter().write("discarded");
            response.reset();
            response.setContentType("text/plain");
            break;
        case "/utf16":
            response.setCharacterEncoding(StandardCharsets.UTF_16);
            break;
        case "/utf16-reset-buffer":
            response.setCharacterEncoding(StandardCharsets.UTF_16);
            response.getWriter().write("discarded");
            response.resetBuffer();
            break;
        case "/invalid":
            response.setCharacterEncoding("fixture-unknown-charset");
            try {
                response.getWriter();
                notes = "accepted";
            } catch (UnsupportedEncodingException expected) {
                notes = "rejected=" + expected.getMessage();
            }
            response.reset();
            response.setContentType("text/plain");
            break;
        default:
            break;
        }

        response.setHeader("X-Startup", startup + ";" + late + ";" + initial);
        response.setHeader("X-Request-Encoding", context.getRequestCharacterEncoding() + ";"
                + request.getCharacterEncoding());
        if ("/stream".equals(request.getPathInfo())) {
            response.getOutputStream().write(new byte[] {(byte) 0x80, (byte) 0xff});
            return;
        }
        if ("/flush".equals(request.getPathInfo())) {
            response.flushBuffer();
            response.setCharacterEncoding(StandardCharsets.UTF_8);
        }
        var writer = response.getWriter();
        response.setHeader("X-Writer", response.getCharacterEncoding() + ";" + notes);
        writer.write("é€");
        writer.write("日本語");
    }
}
