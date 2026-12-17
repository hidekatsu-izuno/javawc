import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;

@WebServlet("/mime")
public final class ServletMimeProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain");
        PrintWriter out = response.getWriter();
        try (InputStream input = getServletContext().getResourceAsStream("/WEB-INF/extensions.txt")) {
            String extensions = new String(input.readAllBytes(), StandardCharsets.US_ASCII);
            for (String extension : extensions.split("\n")) {
                out.println(extension + "=" + getServletContext().getMimeType("file." + extension));
            }
        }
        for (String path : new String[]{"a.tar.GZ", "no-extension", "file.", "a.jpg/file",
                ".woff2", "test.WcDemo", "unknown.javawcUnknown", "logo.AVIF", "data.CsV"}) {
            out.println(path + "=" + getServletContext().getMimeType(path));
        }
    }
}
