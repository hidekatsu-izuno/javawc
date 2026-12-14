import java.io.IOException;
import java.nio.charset.StandardCharsets;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpSession;

@WebServlet("/reset/*")
public class ServletResponseResetProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        String mode = request.getPathInfo();
        HttpSession session = mode.equals("/new") ? null : request.getSession();
        String id = session == null ? null : session.getId();
        if (mode.equals("/rotated")) id = request.changeSessionId();
        response.setStatus(201);
        response.setHeader("X-Prior", "present");
        response.addCookie(new Cookie("application", "present"));
        var writer = response.getWriter();
        writer.write("prior|");
        String before = snapshot(response);
        if (mode.equals("/committed")) response.flushBuffer();
        boolean rejected = false;
        try {
            if (mode.equals("/buffer")) response.resetBuffer();
            else response.reset();
        } catch (IllegalStateException expected) {
            rejected = true;
        }
        if (mode.equals("/new")) {
            session = request.getSession();
            id = session.getId();
        } else if (mode.equals("/rotate-after")) {
            id = request.changeSessionId();
        }
        String report = before + " -> " + snapshot(response) + " rejected=" + rejected
                + " sameSession=" + (request.getSession(false) == session && session.getId().equals(id));
        if (mode.equals("/buffer") || mode.equals("/committed")) {
            boolean stillWriter = false;
            try {
                response.getOutputStream();
            } catch (IllegalStateException expected) {
                stillWriter = true;
            }
            writer.write(report + " stillWriter=" + stillWriter);
        } else {
            response.getOutputStream().write(report.getBytes(StandardCharsets.US_ASCII));
        }
    }

    private static String snapshot(HttpServletResponse response) {
        boolean listsCookie = false;
        for (String name : response.getHeaderNames()) {
            if (name.equalsIgnoreCase("Set-Cookie")) listsCookie = true;
        }
        return response.getStatus() + " " + response.getHeader("X-Prior") + " "
                + (response.getHeader("Set-Cookie") != null) + " "
                + response.getHeaders("Set-Cookie").size() + " " + listsCookie;
    }
}
