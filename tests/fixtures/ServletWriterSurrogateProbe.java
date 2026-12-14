import java.io.IOException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet("/writer-surrogate/*")
public class ServletWriterSurrogateProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        String mode = request.getPathInfo();
        response.setContentType("text/plain");
        response.setCharacterEncoding(mode.equals("/utf16") ? "UTF-16"
                : mode.equals("/latin1") ? "ISO-8859-1" : "UTF-8");
        var writer = response.getWriter();
        if (mode.equals("/buffer-size")) {
            writer.write('\uD83D');
            boolean rejected = false;
            try {
                response.setBufferSize(response.getBufferSize() + 1);
            } catch (IllegalStateException expected) {
                rejected = true;
            }
            response.resetBuffer();
            response.setBufferSize(response.getBufferSize() + 1);
            writer.write("resize rejected=" + rejected);
            return;
        }
        writer.write('[');
        switch (mode) {
        case "/split":
        case "/latin1":
        case "/utf16":
            writer.write('\uD83D');
            writer.write("");
            writer.write(new char[] {'x', '\uDE03', 'y'}, 1, 1);
            break;
        case "/flush":
            writer.write("a\uD83D");
            response.flushBuffer();
            writer.flush();
            writer.write("\uDE03b");
            break;
        case "/reset-buffer":
            writer.write("discard\uD83D");
            response.resetBuffer();
            writer.write("\uDE03");
            break;
        case "/reset":
            writer.write("discard\uD83D");
            response.reset();
            response.setContentType("text/plain;charset=UTF-8");
            writer = response.getWriter();
            writer.write("\uDE03");
            break;
        case "/malformed":
            writer.write("\uD800a\uDC00\uD801\uD83D\uDE03");
            break;
        case "/copy-boundary":
            writer.write("x".repeat(8191) + "\uD83D\uDE03");
            break;
        case "/end":
            writer.write("a\uD83D");
            return;
        case "/close":
            writer.write("a\uD83D");
            writer.close();
            return;
        default:
            throw new AssertionError(mode);
        }
        writer.write(']');
    }
}
