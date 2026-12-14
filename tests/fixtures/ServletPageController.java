import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.*;
import java.io.IOException;

public final class ServletPageController extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest req, HttpServletResponse res)
            throws IOException, ServletException {
        RequestDispatcher view = req.getRequestDispatcher("/WEB-INF/view.jsp");
        req.setAttribute("title", "view");
        req.getServletContext().setAttribute("site.title", req.getParameter("name"));
        if (req.getServletPath().equals("/go")) {
            view.forward(req, res);
        } else {
            res.setContentType("text/plain;charset=UTF-8");
            res.getWriter().write("before\n");
            view.include(req, res);
            res.getWriter().write("after\n");
        }
    }
}
