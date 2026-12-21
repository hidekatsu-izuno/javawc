import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.PrintWriter;

@WebServlet("/mime")
public final class ServletMimeProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain");
        PrintWriter out = response.getWriter();
        for (String path : new String[]{"code.java", "app.mjs", "a.tar.GZ", "no-extension", "file.", "a.jpg/file",
                ".woff2", "test.WcDemo", "unknown.javawcUnknown", "logo.AVIF", "data.CsV"}) {
            out.println(path + "=" + getServletContext().getMimeType(path));
        }
    }
}
