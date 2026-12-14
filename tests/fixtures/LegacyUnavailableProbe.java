import jakarta.servlet.Servlet;
import jakarta.servlet.UnavailableException;
import jakarta.servlet.http.HttpServlet;

@SuppressWarnings("deprecation")
public class LegacyUnavailableProbe extends ServletExceptionProbe {
    static class Handler extends HttpServlet {}

    static void report(UnavailableException ex, Servlet expected) {
        System.out.println(ex.getMessage());
        System.out.println(ex.isPermanent());
        System.out.println(ex.getUnavailableSeconds());
        System.out.println(ex.getServlet() == expected);
        System.out.println(ex.getRootCause() == null);
    }

    public static void main(String[] args) {
        ServletExceptionProbe.main(args);
        Servlet handler = new Handler();
        report(new UnavailableException("gone"), null);
        report(new UnavailableException("retry", 8), null);
        report(new UnavailableException(handler, "disabled"), handler);
        report(new UnavailableException(23, handler, "later"), handler);
        report(new UnavailableException(0, handler, "zero"), handler);
        report(new UnavailableException(-3, null, "unknown"), null);
        report(new UnavailableException(Integer.MAX_VALUE, handler, null), handler);
    }
}
