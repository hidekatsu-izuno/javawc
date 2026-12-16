import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

public class ServletTomcatContextProbe extends HttpServlet {
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        if (request.getParameter("redirect") != null) {
            response.sendRedirect("next?view=full#top");
            return;
        }
        var session = request.getSession();
        var context = getServletContext();
        response.setContentType("text/plain");
        response.getWriter().print(context.getInitParameter("keep") + ":"
                + context.getInitParameter("replace") + ":"
                + context.getInitParameter("extra") + ":" + session.isNew());
    }
}
