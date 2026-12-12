import java.io.IOException;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletException;
import jakarta.servlet.UnavailableException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

public final class ServletUnavailableProbe {
    static int attempts;
    static int starts;
    static int destroyed;
    static int retries;

    @WebServlet(name="temporary", urlPatterns="/temporary")
    public static final class Temporary extends HttpServlet {
        @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws ServletException, IOException {
            if (++attempts == 1) throw new UnavailableException("pause", 1);
            response.getWriter().println("attempt " + attempts);
        }
    }

    @WebServlet(name="startup", urlPatterns="/startup", loadOnStartup=1)
    public static final class Startup extends HttpServlet {
        @Override public void init() throws ServletException {
            starts++;
            throw new UnavailableException("unknown", 0);
        }
    }

    @WebServlet(name="permanent", urlPatterns="/permanent")
    public static final class Permanent extends HttpServlet {
        @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws ServletException {
            throw new UnavailableException("gone");
        }
        @Override public void destroy() { destroyed++; }
    }

    @WebServlet(name="lazy", urlPatterns="/lazy")
    public static final class Lazy extends HttpServlet {
        @Override public void init() throws ServletException {
            throw new UnavailableException("init", 30);
        }
    }

    @WebServlet(name="retry", urlPatterns="/retry")
    public static final class Retry extends HttpServlet {
        @Override public void init() throws ServletException {
            if (++retries == 1) throw new UnavailableException("retry init", 1);
        }
        @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            response.getWriter().println("init " + retries);
        }
    }

    @WebServlet(name="probe", urlPatterns={"/info", "/report", "/ok"})
    public static final class Probe extends HttpServlet {
        @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
                throws IOException {
            if ("/ok".equals(request.getRequestURI())) {
                response.getWriter().println("ok");
                return;
            }
            response.setContentType("text/plain");
            var out = response.getWriter();
            if ("/report".equals(request.getRequestURI())) {
                out.println(request.getAttribute(RequestDispatcher.ERROR_MESSAGE));
                return;
            }
            out.println("starts " + starts + " attempts " + attempts + " destroyed " + destroyed);
            for (UnavailableException ex : new UnavailableException[] {
                    new UnavailableException("gone"), new UnavailableException("later", 42),
                    new UnavailableException("unknown", -2), new UnavailableException("zero", 0)}) {
                out.println(ex.getMessage() + "/" + ex.isPermanent() + "/" + ex.getUnavailableSeconds());
            }
        }
    }
}
