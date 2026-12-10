import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import java.io.IOException;
import java.io.PrintWriter;

public class ServletRedirectLocationProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        HttpServletResponse wrapped = new HttpServletResponseWrapper(response);
        wrapped.setContentType("text/plain");
        wrapped.setHeader("X-Buffered", "first");
        PrintWriter writer = wrapped.getWriter();
        writer.print("buffered");
        switch (request.getParameter("case")) {
            case "keep":
                wrapped.sendRedirect("item?x=1#target", 307, false);
                break;
            case "short":
                wrapped.sendRedirect("../next", false);
                break;
            case "default":
                wrapped.sendRedirect("/end");
                break;
            case "absolute":
                wrapped.sendRedirect("https://other.example/end", 308);
                break;
            case "network":
                wrapped.sendRedirect("//cdn.example/target", 303, true);
                break;
            case "query":
                wrapped.sendRedirect("?a=1", 307, false);
                break;
            case "dots":
                wrapped.sendRedirect("/a/../end/.", 307, false);
                break;
            case "encoded":
                wrapped.sendRedirect("next%20piece#target", 307, false);
                break;
            case "committed":
                wrapped.flushBuffer();
                try {
                    wrapped.sendRedirect("ignored", 307, false);
                } catch (IllegalStateException expected) {
                    writer.print("|committed");
                }
                break;
            case "include":
                request.getRequestDispatcher("/go/inside?case=included").include(request, wrapped);
                writer.print(wrapped.isCommitted() ? "|sealed" : "|open");
                break;
            case "included":
                wrapped.sendRedirect("/ignored", 303, true);
                break;
            default:
                throw new IllegalArgumentException(request.getQueryString());
        }
    }
}
