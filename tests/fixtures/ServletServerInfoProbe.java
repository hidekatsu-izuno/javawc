import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

import java.io.IOException;
import java.io.PrintWriter;
import java.lang.reflect.Modifier;
import java.util.Collections;

public final class ServletServerInfoProbe extends HttpServlet {
    public static final class Startup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            context.setAttribute("server-info-at-startup", context.getServerInfo());
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        ServletContext context = request.getServletContext();
        HttpServletRequest wrapped = new HttpServletRequestWrapper(request) {};
        String info = context.getServerInfo();
        PrintWriter writer = response.getWriter();
        writer.println("identity=" + info);
        writer.println("dispatch=" + info.equals(wrapped.getServletContext().getServerInfo()) + ":"
                + info.equals(getServletContext().getServerInfo()));
        writer.println("startup=" + info.equals(context.getAttribute("server-info-at-startup")));
        writer.println("runtime=" + context.getMajorVersion() + "." + context.getMinorVersion());
        writer.println("effective=" + context.getEffectiveMajorVersion() + "."
                + context.getEffectiveMinorVersion());
        writer.println("parameter=" + context.getInitParameter("server-check") + ":"
                + Collections.list(context.getInitParameterNames()).contains("server-check"));
        writer.println("real=" + context.getRealPath("/asset.txt"));
        try {
            writer.println("abstract=" + Modifier.isAbstract(ServletContext.class
                    .getMethod("getServerInfo").getModifiers()));
        } catch (NoSuchMethodException failure) {
            throw new ServletException(failure);
        }
    }
}
