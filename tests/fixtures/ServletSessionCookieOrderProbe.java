import java.io.IOException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet("/session-cookie-order/*")
public class ServletSessionCookieOrderProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        String mode = request.getPathInfo();
        response.setHeader("X-Before", "present");
        String id;
        switch (mode) {
        case "/duplicates":
        case "/stale":
            String requested = request.getRequestedSessionId();
            var session = request.getSession(false);
            boolean live = session != null && session.getId().equals(requested);
            response.getWriter().write((live ? "live" : requested) + ":"
                    + request.isRequestedSessionIdValid() + ":" + request.isRequestedSessionIdFromCookie());
            return;
        case "/sequence":
            response.addCookie(new Cookie("pref", "before"));
            id = request.getSession().getId();
            response.addCookie(new Cookie("theme", "after"));
            break;
        case "/session-first":
        case "/committed-rotate":
            id = request.getSession().getId();
            response.addCookie(new Cookie("pref", "after"));
            break;
        case "/collide":
            response.addHeader("Set-Cookie", "JSESSIONID=wrong-one; Path=/old");
            response.addCookie(new Cookie("pref", "between"));
            response.addHeader("set-cookie", "JSESSIONID=wrong-two");
            response.addCookie(new Cookie("Jsessionid", "case-different"));
            response.addCookie(new Cookie("JSESSIONID-shadow", "prefix-different"));
            id = request.getSession().getId();
            break;
        case "/rotate":
            request.getSession();
            response.addCookie(new Cookie("pref", "between"));
            response.addCookie(new Cookie("JSESSIONID", "wrong"));
            id = request.changeSessionId();
            break;
        case "/replaced":
            request.getSession();
            response.setHeader("Set-Cookie", "custom=only");
            id = request.changeSessionId();
            break;
        default:
            throw new AssertionError(mode);
        }
        response.setHeader("X-After", "present");
        String before = snapshot(response, id);
        response.flushBuffer();
        String after = snapshot(response, id);
        if (mode.equals("/committed-rotate")) {
            boolean rotated = false;
            try {
                String newId = request.changeSessionId();
                rotated = !newId.equals(id) && request.getSession(false).getId().equals(newId);
            } catch (IllegalStateException expected) {
                // The comparison reports whether rotation is allowed at this point.
            }
            after = snapshot(response, id) + " rotated=" + rotated;
        }
        response.getWriter().write(before + " -> " + after);
    }

    private static String snapshot(HttpServletResponse response, String id) {
        var names = response.getHeaderNames();
        names.remove("Date");
        names.remove("Transfer-Encoding");
        StringBuilder values = new StringBuilder();
        for (String field : response.getHeaders("Set-Cookie")) {
            if (values.length() != 0) values.append(',');
            values.append(normalize(field, id));
        }
        return names + " " + normalize(response.getHeader("Set-Cookie"), id)
                + " " + values;
    }

    private static String normalize(String field, String id) {
        if (field == null) return "null";
        int end = field.indexOf(';');
        if (end >= 0) field = field.substring(0, end);
        return field.equals("JSESSIONID=" + id) ? "JSESSIONID=current" : field;
    }
}
