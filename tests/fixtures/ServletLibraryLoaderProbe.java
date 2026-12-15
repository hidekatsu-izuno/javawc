import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintWriter;
import java.net.URL;
import java.net.URLClassLoader;

@WebServlet("/loader")
public final class ServletLibraryLoaderProbe extends HttpServlet {
    private void check(PrintWriter out, String path, String name) throws IOException {
        URL base = getServletContext().getResource(path);
        out.println(path + " " + (base != null));
        try (URLClassLoader loader = new URLClassLoader(new URL[]{base}, null)) {
            try (InputStream in = loader.getResourceAsStream(name + ".txt")) {
                out.println(name + " " + (in == null ? -1 : in.read()));
            }
            out.println("isolated " + (loader.findResource("Other.txt") == null));
            try {
                Class<?> c = Class.forName("payload." + name, true, loader);
                out.println("defined " + (c.getClassLoader() == loader));
                out.println("package " + c.getPackage().getImplementationTitle() + " " + c.getPackage().isSealed(base));
                out.println("origin " + base.equals(c.getProtectionDomain().getCodeSource().getLocation()));
                java.lang.reflect.Method next = c.getDeclaredMethod("next");
                out.println("calls " + next.invoke(null) + " " + next.invoke(null));
            } catch (ClassNotFoundException ex) {
                out.println("missing " + name);
            } catch (ReflectiveOperationException ex) {
                throw new IOException(ex);
            }
        }
    }

    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        PrintWriter out = response.getWriter();
        check(out, "/WEB-INF/classes/", "App");
        check(out, "/WEB-INF/lib/first.jar", "First");
        check(out, "/WEB-INF/lib/second lib.jar", "Second");
    }
}
