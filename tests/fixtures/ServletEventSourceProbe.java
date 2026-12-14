import java.beans.PropertyChangeEvent;
import java.io.IOException;
import java.lang.reflect.Modifier;
import java.util.EventObject;
import javax.net.ssl.SSLSessionBindingEvent;

import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextAttributeEvent;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletRequestAttributeEvent;
import jakarta.servlet.ServletRequestEvent;
import jakarta.servlet.ServletRequestListener;
import jakarta.servlet.annotation.WebListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpSessionBindingEvent;
import jakarta.servlet.http.HttpSessionEvent;
import jakarta.servlet.http.HttpSessionListener;

@WebServlet("/event-source")
public final class ServletEventSourceProbe extends HttpServlet {
    @WebListener
    public static final class Lifecycle implements ServletContextListener, ServletRequestListener,
            HttpSessionListener {
        static boolean contextSource;
        static boolean requestSource;
        static boolean sessionSource;

        @Override public void contextInitialized(ServletContextEvent event) {
            contextSource = describes(event, event.getServletContext());
        }

        @Override public void requestInitialized(ServletRequestEvent event) {
            requestSource = event.getServletRequest() != null && describes(event, event.getServletContext());
        }

        @Override public void sessionCreated(HttpSessionEvent event) {
            sessionSource = describes(event, event.getSession());
        }
    }

    private static final class SourceView extends ServletContextEvent {
        SourceView(ServletContext context) { super(context); }
        Object inheritedSource() { return source; }
    }

    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var context = request.getServletContext();
        var session = request.getSession();
        var output = response.getWriter();
        output.println(Lifecycle.contextSource + " " + Lifecycle.requestSource + " " + Lifecycle.sessionSource);

        var contextEvent = new ServletContextAttributeEvent(context, "name", request);
        var requestEvent = new ServletRequestAttributeEvent(context, request, "name", session);
        var sessionEvent = new HttpSessionBindingEvent(session, "name");
        output.println(describes(contextEvent, context) + " "
                + (contextEvent.getServletContext() == context && contextEvent.getValue() == request)
                + " " + contextEvent.getName());
        output.println(describes(requestEvent, context) + " "
                + (requestEvent.getServletRequest() == request && requestEvent.getValue() == session)
                + " " + requestEvent.getName());
        output.println(describes(sessionEvent, session) + " "
                + (sessionEvent.getSession() == session && sessionEvent.getValue() == null)
                + " " + sessionEvent.getName());
        try {
            var field = EventObject.class.getDeclaredField("source");
            var view = new SourceView(context);
            output.println((view.inheritedSource() == context) + " "
                    + Modifier.isProtected(field.getModifiers()) + " "
                    + Modifier.isTransient(field.getModifiers()) + " " + (field.getType() == Object.class));
        } catch (ReflectiveOperationException | LinkageError error) {
            output.println(error.getClass().getName());
        }

        var bean = new PropertyChangeEvent(context, "name", null, null);
        output.println((bean.getSource() == context) + " "
                + (bean.getClass().getSuperclass() == ServletContextEvent.class.getSuperclass()) + " "
                + (SSLSessionBindingEvent.class.getSuperclass() == EventObject.class));
        try {
            new ServletContextEvent(null);
            output.println("allowed");
        } catch (IllegalArgumentException expected) {
            output.println(expected.getMessage() + " "
                    + (new ServletRequestEvent(context, null).getServletRequest() == null));
        }
    }

    private static boolean describes(EventObject event, Object source) {
        return event.getSource() == source
                && event.toString().equals(event.getClass().getName() + "[source=" + source + "]");
    }
}
