import java.io.IOException;
import java.io.PrintWriter;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletRequestWrapper;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(name = "endpoint", urlPatterns = "/endpoint")
public final class ServletLocalEndpointProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        out.println("authority=" + request.getServerName() + ":" + request.getServerPort());
        out.println("peer=" + request.getRemoteHost() + ":" + request.getRemotePort());
        out.println("original=" + endpoint(request));
        out.println("generic-wrapper=" + endpoint(new ServletRequestWrapper(request)));
        out.println("http-wrapper=" + endpoint(new HttpServletRequestWrapper(request)));

        HttpServletRequest customized = new HttpServletRequestWrapper(request) {
            @Override
            public String getLocalName() {
                return super.getLocalName() + ".wrapped";
            }
        };
        out.println("nested-wrapper=" + endpoint(new HttpServletRequestWrapper(customized)));
        out.println("socket-preserved=" + endpoint(request));
    }

    private static String endpoint(ServletRequest request) {
        return request.getLocalName() + ":" + request.getLocalAddr() + ":" + request.getLocalPort();
    }
}
