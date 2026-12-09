package probe;

import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.PrintWriter;
import java.util.HashMap;

@WebServlet("/writer")
public final class PrintWriterServletProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain");
        response.setCharacterEncoding("UTF-8");
        HashMap<String, String> labels = new HashMap<>();
        labels.put("stream-error", "writer already selected");
        PrintWriter writer = response.getWriter();
        writer.println(writer == response.getWriter());
        writer.write("[日本語]", 1, 3);
        writer.write(new char[] {'[', 'x', 'y', ']'}, 1, 2);
        writer.append("prefix", 3, 6).append('!');
        writer.println();
        writer.println(response.isCommitted());
        try {
            response.getOutputStream();
        } catch (IllegalStateException expected) {
            writer.println(labels.get("stream-error"));
        }
        writer.flush();
        writer.println(response.isCommitted());
        writer.close();
    }
}
