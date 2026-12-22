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

    public static final class Conditional {
        private final String result;
        public Conditional(String text, long offset) { result = text + offset; }
        public String getBranchValue() { return result; }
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

    // The symbolic call owner need not declare the concrete factory method.
    // The script places this return type in a separate library JAR.
    public interface Delivery {}
    public static final class Pickup implements Delivery {
        public String getRoute() { return "pickup"; }
    }
    public static final class Shipment implements Delivery {
        public String getRoute() { return "shipment"; }
    }
    private interface Sink {
        void store(long token, Delivery value, double weight);
    }
    private static final class Holder implements Sink {
        Delivery latest;
        final Object original;
        Holder(Object original) { this.original = original; }
        public void store(long token, Delivery value, double weight) {
            latest = value;
        }
    }
    public static final class Original {
        public String getSource() { return "constructor"; }
    }
    public static final class Saved {
        public String getSource() { return "helper"; }
    }
    private static void submit(Sink sink, Delivery value) {
        sink.store(77L, value, 2.0);
    }
    private static void save(HttpServletRequest request, Object value) {
        request.setAttribute("viaHelper", value);
    }
    private static void forwardValue(Object value, HttpServletRequest request, int n) {
        if (n == 0) save(request, value);
        else forwardValue(value, request, n - 1);
    }
    private interface Factory {
        Delivery delivery();
        Object produce();
        default Object fallback() { return new DefaultResult(); }
    }
    private interface Specialized extends Factory {}
    private static class Parent {
        public Delivery delivery() { return new Pickup(); }
        public Object produce() { return new InheritedResult(); }
    }
    private static final class Inherited extends Parent implements Specialized {}
    private static final class OverrideFactory implements Factory {
        public Delivery delivery() { return new Shipment(); }
        public Object produce() { return new OverrideResult(); }
    }
    private static abstract class BaseFactory {
        abstract Object virtualValue();
    }
    private static final class SubFactory extends BaseFactory {
        Object virtualValue() { return new VirtualResult(); }
    }
    public static final class InheritedResult {
        private String value = "inherited";
        public String getMarker() { return value; }
        public void setMarker(String value) { this.value = value; }
    }
    public static final class OverrideResult {
        private String value = "overridden";
        public String getMarker() { return value; }
        public void setMarker(String value) { this.value = value; }
    }
    public static final class DefaultResult {
        public String getMarker() { return "default"; }
    }
    public static final class VirtualResult {
        public String getMarker() { return "virtual"; }
    }

    private static Object pass(long before, Object value, double after) {
        Object copy = value;
        return copy;
    }
    private interface Relay {
        Object accept(Object ignored, Object selected);
    }
    private static final class RelayImpl implements Relay {
        public Object accept(Object ignored, Object selected) {
            return pass(1L, selected, 3.0);
        }
    }
    private static Object through(Relay relay, Object first, Object second) {
        return relay.accept(second, first);
    }
    private static Object even(int depth, Object first, Object second) {
        return odd(depth - 1, second, first);
    }
    private static Object odd(int depth, Object first, Object second) {
        if (depth == 0) return pass(0L, first, 0.0);
        return even(depth - 1, first, second);
    }
    public static final class Alpha {
        public String getWay() { return "alpha"; }
    }
    public static final class Beta {
        public String getWay() { return "beta"; }
    }
    public static final class Gamma {
        public String getWay() { return "gamma"; }
    }
    public static final class Delta {
        public String getWay() { return "delta"; }
    }
    public static final class Nested {
        private final String value;
        public Nested(StringBuilder builder) { value = builder.toString(); }
        public String getWay() { return value; }
    }
    public static final class FirstArgument {
        public String getOrigin() { return "first"; }
    }
    public static final class SecondArgument {
        public String getOrigin() { return "second"; }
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
        String alt = req.getParameter("alt");
        req.setAttribute("conditional", new Conditional(
                "yes".equals(alt) ? req.getParameter("alt") : "other",
                alt.length() > 2 ? 7L : 4L));
        req.setAttribute("switched", new Conditional(
                switch (alt.length()) {
                    case 2 -> "short";
                    case 3 -> "long";
                    default -> "other";
                }, 10L));
        Factory factory = "yes".equals(alt) ? new Inherited() : new OverrideFactory();
        req.setAttribute("produced", factory.produce());
        Holder holder = new Holder(new Original());
        submit(holder, factory.delivery());
        req.setAttribute("viaConstructor", holder.original);
        forwardValue(new Saved(), req, 2);
        req.setAttribute("typed", holder.latest);
        req.setAttribute("fallback", factory.fallback());
        BaseFactory base = new SubFactory();
        req.setAttribute("dispatched", base.virtualValue());
        req.setAttribute("forwardedFirst", pass(1L, new FirstArgument(), 2.5));
        req.setAttribute("forwardedSecond", pass(2L, pass(3L, new SecondArgument(), 1.0), 2.0));
        Relay relay = new RelayImpl();
        Object a = new Alpha();
        Object b = new Beta();
        Object c = new Gamma();
        Object d = new Delta();
        req.setAttribute("chained", "yes".equals(alt) ? through(relay, a, b) : through(relay, b, a));
        req.setAttribute("recursive", even("yes".equals(alt) ? 1 : 3, c, d));
        req.setAttribute("nested", through(relay,
                new Nested(new StringBuilder("nested-" + alt)), new Object()));
        recover(req);
        attach(req, 42L, new Parameter());
        req.getSession().setAttribute("payload", SESSION);
        req.getServletContext().setAttribute("payload", contextBean);
        req.getRequestDispatcher("/WEB-INF/bean-attributes.jsp").forward(req, res);
    }
}
