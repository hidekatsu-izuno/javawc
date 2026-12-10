import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import java.io.IOException;
import java.io.PrintWriter;
import java.util.Locale;

public class ServletResponseLocaleProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        HttpServletResponse wrapped = new HttpServletResponseWrapper(response);
        String mode = request.getParameter("mode");
        if ("included".equals(mode)) {
            wrapped.setLocale(Locale.FRENCH);
            wrapped.getWriter().print("inside=" + wrapped.getLocale() + "|");
            return;
        }
        Locale uk = new Locale("en", "GB");
        Locale previous = null;
        if ("default".equals(mode)) {
            previous = Locale.getDefault();
            Locale.setDefault(Locale.ITALIAN);
        }
        StringBuilder state = new StringBuilder();
        check(state, wrapped);
        wrapped.setContentType("text/plain");
        switch (mode) {
            case "default":
                check(state, wrapped);
                Locale.setDefault(previous);
                break;
            case "mapping":
                wrapped.setLocale(uk);
                state.append("same=").append(wrapped.getLocale() == uk).append('|');
                check(state, wrapped);
                wrapped.setLocale(new Locale("en", "AU"));
                check(state, wrapped);
                wrapped.setLocale(Locale.FRANCE);
                check(state, wrapped);
                wrapped.setLocale(Locale.KOREA);
                check(state, wrapped);
                break;
            case "explicit":
                wrapped.setContentType("text/plain;charset=UTF-8");
                wrapped.setLocale(uk);
                check(state, wrapped);
                wrapped.setCharacterEncoding("US-ASCII");
                wrapped.setLocale(Locale.CANADA);
                check(state, wrapped);
                break;
            case "writer":
                PrintWriter writer = wrapped.getWriter();
                wrapped.setLocale(uk);
                check(state, wrapped);
                writer.print(state);
                state.setLength(0);
                wrapped.flushBuffer();
                wrapped.setLocale(Locale.FRANCE);
                check(state, wrapped);
                writer.print(state);
                return;
            case "reset":
                wrapped.setLocale(uk);
                check(state, wrapped);
                wrapped.resetBuffer();
                check(state, wrapped);
                wrapped.reset();
                wrapped.setContentType("text/plain");
                check(state, wrapped);
                break;
            case "null":
                wrapped.setLocale(uk);
                wrapped.setLocale(null);
                check(state, wrapped);
                break;
            case "wire":
                wrapped.setHeader("Content-Language", "manual");
                wrapped.setLocale(uk);
                check(state, wrapped);
                break;
            case "include":
                wrapped.setLocale(Locale.GERMANY);
                RequestDispatcher dispatcher = request.getRequestDispatcher("/probe?mode=included");
                dispatcher.include(request, wrapped);
                check(state, wrapped);
                break;
            default:
                throw new IllegalArgumentException(mode);
        }
        wrapped.getWriter().print(state + "request=" + request.getLocale() + "|é");
    }

    private static void check(StringBuilder state, HttpServletResponse response) {
        state.append(response.getLocale()).append('/').append(response.getCharacterEncoding())
                .append('/').append(response.getHeader("Content-Language"))
                .append('/').append(response.getContentType()).append('|');
    }
}
