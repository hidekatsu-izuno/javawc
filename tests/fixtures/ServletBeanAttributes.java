import jakarta.servlet.ServletException;
import jakarta.servlet.http.*;
import java.io.IOException;

public final class ServletBeanAttributes extends HttpServlet {
    private final ContextBean contextBean = new ContextBean();
    private static final SessionBean SESSION = new SessionBean();

    public static final class RequestBean {
        private String text = "request";
        public String getText() { return text; }
        public void setText(String text) { this.text = text; }
    }
    public static final class AlternateBean {
        private String text = "alternate";
        public String getText() { return text; }
        public void setText(String text) { this.text = text; }
    }
    public static final class SessionBean {
        public String getText() { return "session"; }
    }
    public static final class ContextBean {
        public String getText() { return "application"; }
    }

    public static final class LocalBean {
        private final String text;
        public LocalBean(String text) { this.text = text; }
        public String getLocalText() { return text; }
    }
    public static final class FactoryBean {
        public String getLocalText() { return "factory"; }
    }
    public static final class Direct {
        private final String text;
        public Direct(String text) { this.text = text; }
        public String getDirectText() { return text; }
    }
    private static Object make() { return new FactoryBean(); }
    private static Object make(int depth) {
        if (depth == 0) return make();
        return make(depth - 1);
    }

    public static final class Named {
        private final String value;
        public Named(String value) { this.value = value; }
        public String getName() { return value; }
    }
    public static final class Recovery {
        public String getReason() { return "caught"; }
    }
    public static final class Parameter {
        public String getMessage() { return "argument"; }
    }
    private static void attach(HttpServletRequest req, long offset, Parameter parameter) {
        req.setAttribute("passed", parameter);
    }
    private static void recover(HttpServletRequest req) {
        Object recovery = new Recovery();
        try {
            throw new IllegalArgumentException();
        } catch (IllegalArgumentException expected) {
            req.setAttribute("recovery", recovery);
        }
    }

    public static final class External {
        private String value = "external";
        public String getCustom() { return value; }
        public void setCustom(String value) { this.value = value; }
    }
    public static final class Internal {
        public String getCustom() { return "internal"; }
    }

    @Override
    protected void doGet(HttpServletRequest req, HttpServletResponse res)
            throws IOException, ServletException {
        String slot = req.getParameter("slot");
        if (slot != null) {
            req.setAttribute(slot, new External());
            req.setAttribute("fixed", new Internal());
            req.getRequestDispatcher("/WEB-INF/computed.jsp").forward(req, res);
            return;
        }
        if ("yes".equals(req.getParameter("alt"))) {
            req.setAttribute("payload", new AlternateBean());
        } else {
            req.setAttribute("payload", new RequestBean());
        }
        Object local;
        if ("yes".equals(req.getParameter("alt"))) {
            local = new LocalBean("local");
        } else {
            local = make(1);
        }
        Object alias = local;
        local = new RequestBean();
        req.setAttribute("fromLocal", alias);
        req.setAttribute("direct", new Direct("direct"));
        String key = "yes".equals(req.getParameter("alt")) ? "primary" : "secondary";
        req.setAttribute(key, new Named(req.getParameter("alt")));
        recover(req);
        attach(req, 42L, new Parameter());
        req.getSession().setAttribute("payload", SESSION);
        req.getServletContext().setAttribute("payload", contextBean);
        req.getRequestDispatcher("/WEB-INF/bean-attributes.jsp").forward(req, res);
    }
}
