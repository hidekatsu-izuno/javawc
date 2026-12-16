import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;

public final class ServletPageObjects extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest req, HttpServletResponse res)
            throws IOException, ServletException {
        boolean fill = req.getParameter("fill") != null;
        ArrayList<String> items = new ArrayList<>();
        HashMap<String, String> labels = new HashMap<>();
        if (fill) {
            items.add("a");
            items.add("b");
            labels.put("key", "value");
        }
        req.setAttribute("items", items);
        req.getServletContext().setAttribute("labels", labels);
        req.setAttribute("cursor", items.iterator());
        req.setAttribute("enumeration", Collections.enumeration(items));
        req.setAttribute("words", fill ? new String[]{"A", null, "B"} : new String[0]);
        req.setAttribute("objects", fill ? new Object[]{"A", 42, null, false} : new Object[0]);
        req.setAttribute("ints", fill ? new int[]{-3, 0, 12} : new int[0]);
        req.setAttribute("text", fill ? "X💻" : "");
        req.getRequestDispatcher("/WEB-INF/objects.jsp").forward(req, res);
    }
}
