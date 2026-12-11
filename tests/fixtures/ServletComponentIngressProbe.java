import java.io.IOException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpSession;

@WebServlet(urlPatterns = {"/echo", "/session", "/async"}, loadOnStartup = 1, asyncSupported = true)
public final class ServletComponentIngressProbe extends HttpServlet {
    private String marker;

    @Override
    public void init() {
        marker = System.getProperty("servlet.probe.marker", "initialized");
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        switch (request.getServletPath()) {
        case "/async":
            request.startAsync().dispatch("/echo?message=redispatched");
            break;
        case "/session":
            HttpSession session = request.getSession();
            Integer previous = (Integer) session.getAttribute("calls");
            int count = previous == null ? 1 : previous + 1;
            session.setAttribute("calls", count);
            response.getWriter().println(count);
            break;
        default:
            response.setHeader("X-Java-Protocol", request.getProtocol());
            response.getWriter().println(marker + ":" + request.getDispatcherType() + ":"
                    + request.getParameter("message") + ":" + request.getHeader("X-Message"));
            break;
        }
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var input = request.getInputStream();
        var output = response.getOutputStream();
        int first = input.read();
        if (first >= 0) {
            output.write(first);
        }
        response.setHeader("X-Java-Protocol", request.getProtocol());
        response.flushBuffer();
        byte[] buffer = new byte[4096];
        int read;
        while ((read = input.read(buffer)) >= 0) {
            output.write(buffer, 0, read);
        }
        if (request.isTrailerFieldsReady()) {
            String digest = request.getTrailerFields().get("x-digest");
            if (digest != null) {
                output.print("|" + digest);
            }
        }
    }
}
