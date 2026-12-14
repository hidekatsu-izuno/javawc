import java.io.IOException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet("/date")
public class ServletDateHeaderProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var wrapper = new HttpServletRequestWrapper(request);
        response.setContentType("text/plain;charset=UTF-8");
        var writer = response.getWriter();
        try {
            writer.println(wrapper.getDateHeader("x-probe-date"));
        } catch (IllegalArgumentException failure) {
            writer.println("IllegalArgumentException: " + failure.getMessage());
        }
    }
}
