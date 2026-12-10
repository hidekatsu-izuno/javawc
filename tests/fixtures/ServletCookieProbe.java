import java.io.IOException;
import java.util.AbstractMap.SimpleImmutableEntry;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(urlPatterns = {"/read", "/add", "/validation", "/include", "/included", "/committed", "/equality", "/attributes"})
public class ServletCookieProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        response.setContentType("text/plain;charset=UTF-8");
        if (request.getDispatcherType() == DispatcherType.INCLUDE) {
            response.addCookie(new Cookie("inside", "skip"));
            response.getWriter().write("included");
            return;
        }
        switch (request.getServletPath()) {
        case "/read":
            read(request, response);
            return;
        case "/add":
            add(response);
            return;
        case "/validation":
            validate(response);
            return;
        case "/equality":
            equality(response);
            return;
        case "/attributes":
            attributes(response);
            return;
        case "/include":
            request.getRequestDispatcher("/included").include(request, response);
            response.addCookie(new Cookie("outside", "one"));
            return;
        case "/committed":
            response.addCookie(new Cookie("before", "one"));
            response.flushBuffer();
            response.addCookie(new Cookie("after", "skip"));
            response.addCookie(null);
            response.getWriter().write("committed");
            return;
        default:
            throw new ServletException("unexpected path");
        }
    }

    private static void read(HttpServletRequest request, HttpServletResponse response) throws IOException {
        Cookie[] cookies = request.getCookies();
        var writer = response.getWriter();
        if (cookies == null) {
            writer.write("null");
            return;
        }
        writer.write("same=" + (cookies == request.getCookies()));
        for (Cookie cookie : cookies) {
            writer.write(";" + cookie.getName() + "=" + cookie.getValue());
        }
        cookies[0].setValue("changed");
        writer.write(";" + request.getCookies()[0].getValue());
    }

    @SuppressWarnings("removal")
    private static void add(HttpServletResponse response) throws IOException {
        Cookie original = new Cookie("pref", "\"a=b\"");
        original.setDomain("EXAMPLE.COM");
        original.setPath("/app");
        original.setSecure(true);
        original.setHttpOnly(true);
        original.setAttribute("SameSite", "Lax");
        original.setAttribute("Priority", "High");
        original.setAttribute("Partitioned", "");
        original.setAttribute("MAX-AGE", "+60");
        original.setComment("ignored");
        original.setVersion(1);
        response.addCookie(original);

        var clone = (Cookie) original.clone();
        clone.setValue(null);
        clone.setMaxAge(0);
        clone.setSecure(false);
        clone.setHttpOnly(false);
        clone.setAttribute("partitioned", null);
        clone.setAttribute("PRIORITY", "Low");
        response.addCookie(clone);

        var attributes = original.getAttributes();
        String modification = failure(() -> attributes.put("Path", "/wrong"));
        response.getWriter().write(original.getDomain() + ";" + original.getPath()
                + ";" + original.getMaxAge() + ";" + original.getSecure() + ";" + original.isHttpOnly()
                + ";" + attributes.get("Path") + ";" + attributes.size()
                + ";" + original.getAttribute("pRiOrItY") + ";" + clone.getAttribute("Priority")
                + ";" + original.getAttribute("max-age") + ";" + original.getVersion()
                + ";" + original.getComment() + ";" + modification);
    }

    private static void validate(HttpServletResponse response) throws IOException {
        Cookie example = new Cookie("good", "value");
        String result = failure(() -> new Cookie("bad name", "value"))
                + ";" + failure(() -> new Cookie("", "value"))
                + ";" + failure(() -> example.setAttribute("bad;attr", "value"))
                + ";" + failure(() -> example.setAttribute("max-age", "bad"))
                + ";" + failure(() -> response.addCookie(new Cookie("bad", "a b")))
                + ";" + failure(() -> response.addCookie(null));
        response.addCookie(example);
        response.getWriter().write(result);
    }

    private static void equality(HttpServletResponse response) throws IOException {
        var left = new Cookie("same", "雪\ud800");
        var right = new Cookie("same", "雪\ud800");
        left.setPath("/app");
        left.setAttribute("Priority", "High");
        right.setAttribute("PRIORITY", "High");
        right.setPath("/app");
        var clone = (Cookie) left.clone();
        response.getWriter().write(left.equals(left) + ";" + left.equals(right) + ";" + left.equals(clone)
                + ";" + left.hashCode() + ";" + right.hashCode() + ";" + clone.hashCode());
        clone.setValue("雪\ud801");
        response.getWriter().write(";" + left.equals(clone) + ";" + left.equals(null)
                + ";" + left.equals("same"));

        var pristine = new Cookie("empty", null);
        var removed = new Cookie("empty", null);
        removed.setPath("/app");
        removed.setPath(null);
        var first = new DerivedCookie();
        var second = new DerivedCookie();
        response.getWriter().write(";" + pristine.equals(removed) + ";" + (pristine.hashCode() == removed.hashCode())
                + ";" + pristine.equals(first) + ";" + first.equals(second) + ";" + first.hashCode());
    }

    private static class DerivedCookie extends Cookie {
        DerivedCookie() {
            super("empty", null);
        }
    }

    private static void attributes(HttpServletResponse response) throws IOException {
        var cookie = new Cookie("pref", "value");
        var initiallyEmpty = cookie.getAttributes();
        cookie.setPath("/first");
        cookie.setAttribute("Priority", "High");
        var view = cookie.getAttributes();
        var keys = view.keySet();
        var values = view.values();
        var entries = view.entrySet();
        var entry = entries.iterator().next();
        var stable = values.iterator();
        var clone = (Cookie) cookie.clone();
        var cloneView = clone.getAttributes();

        cookie.setAttribute("PATH", "/second");
        var writer = response.getWriter();
        writer.write(initiallyEmpty.size() + ";" + view.get("path") + ";" + view.containsKey("PaTh")
                + ";" + keys.contains("PATH") + ";" + values.contains("/second")
                + ";" + entries.contains(new SimpleImmutableEntry<>("PATH", "/second"))
                + ";" + entry.getKey() + ";" + entry.getValue() + ";" + stable.next()
                + ";" + cloneView.get("pAtH"));
        writer.write(";" + failure(() -> view.put("Path", "/wrong"))
                + ";" + failure(() -> keys.remove("path"))
                + ";" + failure(() -> values.remove("/second"))
                + ";" + failure(() -> entries.clear())
                + ";" + failure(() -> entry.setValue("/wrong"))
                + ";" + failure(() -> view.get(null))
                + ";" + failure(() -> view.get(new Object())));

        var stale = entries.iterator();
        cookie.setAttribute("SameSite", "Strict");
        writer.write(";" + failure(stale::next));
        clone.setPath("/clone");
        cookie.setPath(null);
        writer.write(";" + view.size() + ";" + keys.size() + ";" + values.size() + ";" + entries.size()
                + ";" + view.getOrDefault("path", "absent") + ";" + cloneView.get("PATH"));
        for (var element : entries) {
            writer.write(";" + element.getKey() + "=" + element.getValue());
        }
        cookie.setAttribute("Priority", null);
        cookie.setAttribute("SameSite", null);
        writer.write(";" + view.isEmpty() + ";" + view.get(null));
    }

    private static String failure(Runnable action) {
        try {
            action.run();
            return "accepted";
        } catch (RuntimeException expected) {
            return expected.getClass().getSimpleName();
        }
    }
}
