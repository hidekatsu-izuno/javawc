import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;

@WebServlet({"/ping", "/compute"})
public final class ComputeBenchServlet extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest req, HttpServletResponse resp) throws IOException {
        resp.setContentType("text/plain");
        if (req.getServletPath().equals("/ping")) {
            resp.getWriter().write("ok");
        } else {
            int factor = Integer.parseInt(req.getParameter("n"));
            resp.getWriter().write(Integer.toString(AutoParallelProbe.range(1<<23, factor, 17)));
        }
    }
}
