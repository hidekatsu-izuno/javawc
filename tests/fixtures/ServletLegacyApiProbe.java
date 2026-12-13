import java.io.IOException;
import javax.servlet.*;
import javax.servlet.annotation.WebServlet;
import javax.servlet.http.*;

@SuppressWarnings("deprecation")
@WebServlet("/legacy")
public final class ServletLegacyApiProbe extends HttpServlet {
    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws ServletException, IOException {
        ServletContext context = getServletContext();
        HttpServletResponse wrapped = new HttpServletResponseWrapper(response);
        HttpServletRequest incoming = new HttpServletRequestWrapper(request);
        wrapped.setStatus(202, "legacy");
        var out = wrapped.getWriter();
        out.println(context.getServlet(getServletName()) == null);
        out.println(context.getServlets().hasMoreElements());
        out.println(context.getServletNames().hasMoreElements());
        out.println(java.util.Objects.equals(incoming.getRealPath("/legacy"), context.getRealPath("/legacy")));
        context.log(new Exception("detail"), "legacy message");
        HttpSession session = incoming.getSession();
        HttpSessionContext directory = session.getSessionContext();
        out.println(directory == session.getSessionContext());
        out.println(directory.getIds().hasMoreElements());
        out.println(directory.getSession(session.getId()) == null);
        session.putValue("old", "present");
        out.println(session.getAttribute("old") + " " + session.getValueNames().length);
        session.removeValue("old");
        out.println(session.getValue("old") == null);
        out.println(incoming.isRequestedSessionIdFromUrl() == incoming.isRequestedSessionIdFromURL());
        out.println(wrapped.encodeUrl("/target").equals(wrapped.encodeURL("/target")));
        out.println(wrapped.encodeRedirectUrl("/target").equals(wrapped.encodeRedirectURL("/target")));
    }
}
