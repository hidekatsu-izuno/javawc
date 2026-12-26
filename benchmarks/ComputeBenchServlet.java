import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;

@WebServlet({"/ping", "/compute", "/json", "/io"})
public final class ComputeBenchServlet extends BenchServlet {
    @Override
    protected void doPost(HttpServletRequest req, HttpServletResponse resp) throws IOException {
        if (!req.getServletPath().equals("/io") || req.getInputStream().read() != 65) {
            resp.sendError(400);
            return;
        }
        resp.getWriter().write("ok");
    }

    @Override
    protected void doGet(HttpServletRequest req, HttpServletResponse resp) throws IOException, jakarta.servlet.ServletException {
        if (req.getServletPath().equals("/json")) {
            super.doGet(req, resp);
            return;
        }
        resp.setContentType("text/plain");
        if (req.getServletPath().equals("/ping")) {
            resp.getWriter().write("ok");
        } else {
            int factor = Integer.parseInt(req.getParameter("n"));
            resp.getWriter().write(Integer.toString(AutoParallelProbe.range(1<<23, factor, 17)));
        }
    }
}
