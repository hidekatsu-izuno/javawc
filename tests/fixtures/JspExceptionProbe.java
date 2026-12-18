import jakarta.servlet.jsp.JspException;
import jakarta.servlet.jsp.JspTagException;
import jakarta.servlet.jsp.SkipPageException;

@SuppressWarnings("deprecation")
public class JspExceptionProbe {
    static class Overridden extends JspException {
        Overridden(Throwable cause) { super("outer", cause); }
        @Override public Throwable getCause() { return null; }
    }

    static void check(JspException ex, Throwable cause) {
        System.out.println(ex.getClass().getSimpleName() + " " + ex.getMessage());
        System.out.println(ex.getCause() == cause);
        System.out.println(ex.getRootCause() == cause);
    }

    public static void main(String[] args) {
        Throwable cause = new IllegalArgumentException("inner");
        for (JspException ex : new JspException[]{
                new JspException(), new JspTagException(), new SkipPageException(),
                new JspException("jsp"), new JspTagException("tag"), new SkipPageException("skip")}) {
            check(ex, null);
            ex.initCause(cause);
            check(ex, cause);
        }
        check(new JspException(cause), cause);
        check(new JspTagException(cause), cause);
        check(new SkipPageException(cause), cause);
        check(new JspException("jsp", cause), cause);
        check(new JspTagException("tag", cause), cause);
        check(new SkipPageException("skip", cause), cause);
        check(new Overridden(cause), null);
        JspException locked = new JspException((Throwable) null);
        check(locked, null);
        try {
            locked.initCause(cause);
            throw new AssertionError("cause already initialized");
        } catch (IllegalStateException expected) {
            System.out.println("locked");
        }
    }
}
