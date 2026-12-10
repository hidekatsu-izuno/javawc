import java.io.IOException;
import java.io.PrintWriter;
import java.util.Collection;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.Cookie;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;

@WebServlet({"/response-headers", "/response-included"})
public class ServletResponseHeaderProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        if (request.getDispatcherType() == DispatcherType.INCLUDE) {
            response.addIntHeader("X-Number", 2);
            response.setIntHeader("X-Included", 1);
            response.setHeader("X-Number", null);
            response.setHeader(null, null);
            response.getWriter().write(response.getHeader("x-number") + ":"
                    + response.getHeaders("X-Number") + ":"
                    + response.getHeaderNames().contains("X-Number"));
            return;
        }
        if (request.getQueryString() == null) {
            inspect(new HttpServletResponseWrapper(response));
            return;
        }
        switch (request.getQueryString()) {
            case "special":
                special(response);
                break;
            case "lifecycle":
                lifecycle(response);
                break;
            case "session":
                session(request, response);
                break;
            case "nullable":
                nullable(new HttpServletResponseWrapper(response));
                break;
            case "nullable-special":
                nullableSpecial(new HttpServletResponseWrapper(response));
                break;
            case "nullable-cookie":
                nullableCookie(request, new HttpServletResponseWrapper(response));
                break;
            case "include":
                response.setIntHeader("X-Number", -7);
                request.getRequestDispatcher("/response-included").include(request, response);
                response.getWriter().write(":" + response.containsHeader("X-Included"));
                break;
            default:
                throw new ServletException("unexpected test mode");
        }
    }

    private static void inspect(HttpServletResponse response) throws IOException {
        response.setHeader("X-RePeAt", "one");
        response.addHeader("x-repeat", "two");
        response.addHeader("X-REPEAT", "one");
        response.addHeader("X-Empty", "");
        response.addIntHeader("X-Int", Integer.MIN_VALUE);
        response.addIntHeader("x-int", Integer.MAX_VALUE);
        response.addIntHeader(null, 5);
        response.setIntHeader("", 5);
        response.addCookie(new Cookie("sample", "one"));
        Collection<String> names = response.getHeaderNames();
        Collection<String> values = response.getHeaders("x-REPEAT");
        PrintWriter out = response.getWriter();
        out.println(names);
        out.println(response.getHeader("x-REPEAT"));
        out.println(values);
        out.println(response.getHeaders("X-InT"));
        out.println(response.getHeader(null) + ":" + response.getHeader("missing"));
        out.println(response.getHeaders(null) + ":" + response.getHeaders("missing"));
        out.println(response.getHeader("X-Empty") + ":" + response.containsHeader("x-empty"));
        out.println(response.getHeader("Set-Cookie"));
        response.setIntHeader("x-repeat", -12);
        out.println(response.getHeaderNames());
        out.println(response.getHeaders("X-RePeAt"));
        names.add("Local");
        values.add("local");
        out.println(names);
        out.println(values);
        out.println(response.getHeaderNames().contains("Local") + ":"
                + response.getHeaders("x-repeat").contains("local"));
    }

    private static void special(HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        response.setContentLength(4);
        response.addIntHeader("content-length", 5);
        String type = response.getHeader("CONTENT-TYPE");
        String length = response.getHeader("Content-Length");
        response.setHeader("X-Info", type + ":" + length + ":" + response.getHeaderNames());
        response.setHeader("X-Values", response.getHeaders("content-type") + ":"
                + response.getHeaders("CONTENT-LENGTH") + ":"
                + isImmutable(response.getHeaders(null)) + ":"
                + isImmutable(response.getHeaders("CONTENT-LENGTH")));
        response.getWriter().write("short");
    }

    private static boolean isImmutable(Collection<String> values) {
        try {
            values.add("local");
            return false;
        } catch (UnsupportedOperationException e) {
            return true;
        }
    }

    private static void lifecycle(HttpServletResponse response) throws IOException {
        response.setIntHeader("X-Abandoned", 1);
        Collection<String> previous = response.getHeaderNames();
        response.reset();
        response.setIntHeader("X-Current", 2);
        response.flushBuffer();
        response.setIntHeader("X-Current", 3);
        response.addIntHeader("X-Late", 4);
        response.setHeader("X-Current", null);
        response.addHeader(null, null);
        response.getWriter().write(previous + ":" + response.getHeader("X-Abandoned") + ":"
                + response.getHeaders("x-current") + ":" + response.getHeaders("x-late"));
    }

    private static void session(HttpServletRequest request, HttpServletResponse response) throws IOException {
        request.getSession();
        String before = response.getHeader("Set-Cookie");
        response.flushBuffer();
        String after = response.getHeader("set-cookie");
        response.getWriter().write(before.startsWith("JSESSIONID=") + ":" + before.equals(after));
    }

    private static void nullable(HttpServletResponse response) throws IOException {
        response.setHeader(null, "ignored");
        response.setHeader("", "ignored");
        response.addHeader(null, "ignored");
        response.addHeader("", "ignored");
        response.setHeader("X-Removed", "one");
        response.addHeader("x-removed", "two");
        Collection<String> before = response.getHeaders("X-Removed");
        response.setHeader("X-REMOVED", null);
        response.addHeader("X-Missing", null);
        response.setHeader("X-Kept", "value");
        response.addHeader("X-Kept", null);
        response.addHeader("X-Empty", "");
        response.getWriter().write(before + ":" + response.getHeader("X-Removed") + ":"
                + response.getHeaders("X-Removed") + ":" + response.getHeaderNames());
    }

    private static void nullableSpecial(HttpServletResponse response) throws IOException {
        response.setHeader("Content-Type", "text/plain;charset=UTF-8");
        response.addHeader("content-type", null);
        String type = response.getContentType();
        response.setHeader("content-type", null);
        response.setContentLength(9);
        response.addHeader("content-length", null);
        String length = response.getHeader("content-length");
        response.setHeader("content-length", "invalid");
        String invalid = response.getHeader("content-length");
        response.setContentLength(9);
        response.setHeader("content-length", null);
        response.setHeader("X-Info", type + ":" + response.getContentType() + ":"
                + length + ":" + invalid + ":" + response.getHeader("content-length") + ":"
                + response.getHeaderNames());
        response.getOutputStream().print("body");
    }

    private static void nullableCookie(HttpServletRequest request, HttpServletResponse response) throws IOException {
        request.getSession();
        response.addCookie(new Cookie("extra", "two"));
        int before = response.getHeaders("set-cookie").size();
        response.setHeader("Set-Cookie", "replacement=three");
        String replacement = response.getHeaders("Set-Cookie").toString();
        response.setHeader("SET-COOKIE", null);
        response.getWriter().write(before + ":" + replacement + ":"
                + response.getHeaders("set-cookie") + ":" + response.containsHeader("Set-Cookie"));
    }
}
