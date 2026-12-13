import java.io.IOException;
import java.io.PrintWriter;
import java.io.Serializable;
import jakarta.servlet.http.*;

public class ServletDistributableProbe extends HttpServlet {
    static class Local implements HttpSessionBindingListener, HttpSessionActivationListener {
        int binds;
        int unbinds;
        public void valueBound(HttpSessionBindingEvent event) { binds++; }
        public void valueUnbound(HttpSessionBindingEvent event) { unbinds++; }
    }

    static class Shared extends Local implements Serializable {
        // Attribute assignment only checks the outer object.
        Object nested = new Object();
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        if (request.getRequestURI().equals("/ok")) {
            out.println("ok");
            return;
        }
        HttpSession session = request.getSession();
        Shared old = new Shared();
        Local replacement = new Local();
        session.setAttribute("item", old);
        try {
            session.setAttribute("item", replacement);
            out.println("accepted");
        } catch (IllegalArgumentException e) {
            out.println(e.getMessage());
        }
        out.println("before " + (session.getAttribute("item") == old) + " "
                + old.binds + " " + old.unbinds + " " + replacement.binds);
        session.setAttribute("item", null);
        out.println("after " + (session.getAttribute("item") == null) + " "
                + old.unbinds + " " + replacement.unbinds);
        Object[] array = {new Object()};
        session.setAttribute("array", array);
        session.setAttribute("number", 42);
        session.setAttribute("text", "hello");
        out.println("other " + (session.getAttribute("array") == array) + " "
                + session.getAttribute("number") + " " + session.getAttribute("text"));
        try {
            session.setAttribute(null, new Object());
        } catch (IllegalArgumentException e) {
            out.println(e.getMessage());
        }
        String excluded = "org.apache.catalina.valves.CrawlerSessionManagerValve";
        Object marker = new Object();
        session.setAttribute(excluded, marker);
        request.setAttribute("local", marker);
        getServletContext().setAttribute("local", marker);
        out.println("local " + (session.getAttribute(excluded) == marker) + " "
                + (request.getAttribute("local") == marker) + " "
                + (getServletContext().getAttribute("local") == marker));
        HttpSessionActivationListener listener = old;
        HttpSessionEvent event = new HttpSessionEvent(session);
        listener.sessionWillPassivate(event);
        listener.sessionDidActivate(event);
        session.invalidate();
    }
}
