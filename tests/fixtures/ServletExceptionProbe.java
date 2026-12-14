import jakarta.servlet.ServletException;
import jakarta.servlet.UnavailableException;

public class ServletExceptionProbe {
    static class Overridden extends ServletException {
        Overridden(Throwable cause) { super("message", cause); }

        @Override
        public Throwable getCause() { return null; }
    }

    public static void main(String[] args) {
        Throwable cause = new IllegalArgumentException("cause");
        ServletException later = new ServletException("later");
        System.out.println(later.getRootCause() == null);
        System.out.println(later.initCause(cause) == later);
        System.out.println(later.getCause() == cause);
        System.out.println(later.getRootCause() == null);
        ServletException direct = new ServletException(cause);
        System.out.println(direct.getCause() == cause);
        System.out.println(direct.getRootCause() == cause);
        ServletException overridden = new Overridden(cause);
        System.out.println(overridden.getCause() == null);
        System.out.println(overridden.getRootCause() == cause);
        UnavailableException retry = new UnavailableException("retry", 8);
        System.out.println(retry.getUnavailableSeconds());
        System.out.println(retry.isPermanent());
        System.out.println(new UnavailableException("gone").isPermanent());
    }
}
