import java.io.IOException;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(value = "/encoding/*", loadOnStartup = 1)
public class ServletContextEncodingProbe extends HttpServlet {
    private static String startup;
    private String eager;

    public static class Startup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            var context = event.getServletContext();
            String before = context.getRequestCharacterEncoding();
            context.setRequestCharacterEncoding("fixture-unknown-charset");
            String literal = context.getRequestCharacterEncoding();
            String malformed = "fixture-\ud800";
            context.setRequestCharacterEncoding(malformed);
            boolean preserved = malformed.equals(context.getRequestCharacterEncoding());
            context.setRequestCharacterEncoding((String) null);
            String cleared = context.getRequestCharacterEncoding();
            String nullCharset;
            try {
                context.setRequestCharacterEncoding((Charset) null);
                nullCharset = "accepted";
            } catch (NullPointerException expected) {
                nullCharset = "rejected";
            }
            context.setRequestCharacterEncoding(StandardCharsets.UTF_8);
            startup = before + ";" + literal + ";" + preserved + ";" + cleared + ";" + nullCharset + ";"
                    + context.getRequestCharacterEncoding();
        }
    }

    @Override
    public void init() {
        var context = getServletContext();
        eager = context.getRequestCharacterEncoding();
        context.setRequestCharacterEncoding("UTF8");
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
        switch (request.getPathInfo()) {
        case "/request-string":
            request.setCharacterEncoding("ISO8859_1");
            break;
        case "/request-charset":
            request.setCharacterEncoding(StandardCharsets.UTF_8);
            break;
        case "/request-clear":
            request.setCharacterEncoding("UTF-8");
            request.setCharacterEncoding((String) null);
            break;
        case "/request-clear-charset":
            request.setCharacterEncoding(StandardCharsets.ISO_8859_1);
            request.setCharacterEncoding((Charset) null);
            break;
        default:
            break;
        }

        var context = request.getServletContext();
        String late = attempt(() -> context.setRequestCharacterEncoding("ISO-8859-1"))
                + ";" + attempt(() -> context.setRequestCharacterEncoding(StandardCharsets.ISO_8859_1));
        response.setContentType("text/plain;charset=UTF-8");
        response.getWriter().println(startup + ";" + eager + ";" + late + ";"
                + context.getRequestCharacterEncoding() + ";" + request.getCharacterEncoding() + ";"
                + request.getParameter("q") + ";" + request.getParameter("text"));
    }

    private static String attempt(Runnable change) {
        try {
            change.run();
            return "accepted";
        } catch (IllegalStateException expected) {
            return "rejected";
        }
    }
}
