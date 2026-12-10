import java.io.IOException;
import java.io.PrintWriter;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(name = "origin", urlPatterns = {"/origin/*", "/target/*"})
public class ServletOriginProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest original, HttpServletResponse response)
            throws IOException, ServletException {
        response.setContentType("text/plain;charset=UTF-8");
        if (original.getDispatcherType() == DispatcherType.REQUEST) {
            if ("/include".equals(original.getPathInfo())) {
                original.getRequestDispatcher("/target/included?internal=yes").include(original, response);
                return;
            }
            if ("/forward".equals(original.getPathInfo())) {
                original.getRequestDispatcher("/target/forwarded%20path?internal=yes").forward(original, response);
                return;
            }
        }

        HttpServletRequest request = new HttpServletRequestWrapper(original);
        ServletContext context = getServletContext();
        PrintWriter out = response.getWriter();
        out.println("versions=" + context.getMajorVersion() + "." + context.getMinorVersion()
                + ":" + context.getEffectiveMajorVersion() + "." + context.getEffectiveMinorVersion());
        out.println("transport=" + request.getProtocol() + ":" + request.getScheme() + ":" + request.isSecure());
        out.println("authority=" + request.getServerName() + ":" + request.getServerPort());
        StringBuffer url = request.getRequestURL();
        out.println("url=" + url.append("#local"));
        out.println("url=" + request.getRequestURL());
        out.println("target=" + request.getDispatcherType() + ":" + request.getRequestURI() + ":" + request.getQueryString());
        out.println("peer=" + request.getRemoteAddr() + ":" + request.getRemoteHost() + ":" + request.getRemotePort());
        out.println("socket=" + request.getLocalAddr() + ":" + request.getLocalPort());
    }
}
