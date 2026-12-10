import jakarta.servlet.DispatcherType;
import jakarta.servlet.ServletConnection;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@WebServlet(urlPatterns = {"/remember", "/inspect", "/forward", "/async", "/dispatch"},
        asyncSupported = true)
public class ServletRequestIdentityProbe extends HttpServlet {
    private static volatile ServletConnection saved;

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws ServletException, IOException {
        var wrapper = new HttpServletRequestWrapper(request);
        ServletConnection connection = wrapper.getServletConnection();
        String id = wrapper.getRequestId();
        String protocolId = wrapper.getProtocolRequestId();
        var path = wrapper.getServletPath();
        if ("/forward".equals(path) || "/async".equals(path)) {
            wrapper.setAttribute("request-id", id);
            wrapper.setAttribute("protocol-id", protocolId);
            wrapper.setAttribute("connection", connection);
            if ("/forward".equals(path)) {
                wrapper.getRequestDispatcher("/dispatch").forward(wrapper, response);
            } else {
                wrapper.startAsync().dispatch("/dispatch");
            }
            return;
        }
        if ("/remember".equals(path)) saved = connection;

        ServletConnection previous = saved;
        DispatcherType dispatch = wrapper.getDispatcherType();
        boolean dispatchStable = dispatch == DispatcherType.REQUEST
                || (wrapper.getAttribute("request-id") == id && wrapper.getAttribute("connection") == connection
                && wrapper.getAttribute("protocol-id") == protocolId);
        response.getWriter().println(id + "|" + connection.getConnectionId() + "|"
                + wrapper.getProtocol() + "|" + connection.getProtocol() + "|" + connection.isSecure() + "|"
                + connection.getProtocolConnectionId().isEmpty() + "|"
                + (id == request.getRequestId()) + "|" + (connection == request.getServletConnection()) + "|"
                + (connection == previous) + "|"
                + (previous == null ? "" : previous.getConnectionId()) + "|"
                + dispatch.name() + "|" + dispatchStable + "|" + protocolId + "|"
                + (protocolId == request.getProtocolRequestId()) + "|" + (protocolId == ""));
    }
}
