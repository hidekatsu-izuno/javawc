import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.Collections;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletTempDirectoryProbe extends HttpServlet {
    private static File startup;

    public static final class Listener implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            startup = (File) event.getServletContext().getAttribute(ServletContext.TEMPDIR);
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        ServletContext context = getServletContext();
        String key = ServletContext.TEMPDIR;
        File dir = (File) context.getAttribute(key);
        var out = response.getWriter();
        out.println("directory=" + (dir == startup) + ":" + dir.isAbsolute() + ":"
                + dir.isDirectory() + ":" + dir.canRead() + ":" + dir.canWrite());
        context.setAttribute(key, new Object());
        boolean unchanged = context.getAttribute(key) == dir;
        context.removeAttribute(key);
        out.println("binding=" + unchanged + ":" + (context.getAttribute(key) == dir)
                + ":" + Collections.list(context.getAttributeNames()).contains(key));

        File data = new File(dir, "request.bin");
        if (request.getRequestURI().equals("/write")) {
            out.println("new=" + data.createNewFile());
            try (FileOutputStream stream = new FileOutputStream(data)) {
                stream.write(123);
            }
        } else {
            try (FileInputStream stream = new FileInputStream(data)) {
                out.println("read=" + stream.read() + ":" + stream.read());
            }
            out.println("deleted=" + data.delete());
            // The host must remove this non-empty directory at shutdown.
            out.println("left=" + new File(dir, "cleanup.bin").createNewFile());
        }
    }
}
