import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

public class ServletTomcatContextProbe extends HttpServlet {
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        String redirect = request.getParameter("redirect");
        if (redirect != null) {
            String target = "next?view=full&name=O'Neil#top";
            if (redirect.startsWith("above")) {
                response.getWriter().print("original");
                response.sendRedirect("../../../outside", 307, redirect.equals("above-clear"));
                response.getWriter().print("late");
            } else if (redirect.equals("keep")) {
                response.getWriter().print("original");
                response.sendRedirect(target, 307, false);
            } else if (redirect.equals("stream")) {
                response.setCharacterEncoding("UTF-16BE");
                response.getOutputStream().write(65);
                response.sendRedirect(target, 303, true);
            } else {
                response.sendRedirect(target);
            }
            return;
        }
        var context = getServletContext();
        if (request.getParameter("resources") != null) {
            var out = response.getWriter();
            for (String name : new String[]{"marker.txt", "/marker.txt"}) {
                try {
                    out.print(context.getResource(name) != null);
                } catch (java.net.MalformedURLException e) {
                    out.print("malformed");
                }
                try (var input = context.getResourceAsStream(name)) {
                    out.println(":" + (input == null ? -1 : input.read()));
                }
            }
            try {
                context.getResourcePaths("WEB-INF/");
                out.println("accepted");
            } catch (IllegalArgumentException e) {
                out.println("rejected");
            }
            return;
        }
        var session = request.getSession();
        response.setContentType("text/plain");
        response.getWriter().print(context.getInitParameter("keep") + ":"
                + context.getInitParameter("replace") + ":"
                + context.getInitParameter("extra") + ":" + session.isNew());
    }
}
