package probe;

import jakarta.annotation.PreDestroy;
import jakarta.annotation.Priority;
import jakarta.enterprise.inject.Alternative;
import jakarta.enterprise.inject.Stereotype;
import jakarta.enterprise.inject.Typed;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.IllegalProductException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import jakarta.annotation.PostConstruct;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.context.SessionScoped;
import jakarta.enterprise.context.NormalScope;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.ContextException;
import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.BusyConversationException;
import jakarta.enterprise.context.NonexistentConversationException;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Vetoed;
import jakarta.enterprise.inject.TransientReference;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.inject.Scope;
import jakarta.inject.Qualifier;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@WebServlet(urlPatterns = "/*", asyncSupported = true)
public class ServletCdiProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Region {
        String value();
        @Nonbinding String note() default "";
    }

    @Stereotype @Alternative @Priority(80) @ApplicationScoped
    @Retention(RetentionPolicy.RUNTIME) @Target(ElementType.TYPE)
    public @interface Preferred {}

    @Stereotype @Preferred @Retention(RetentionPolicy.RUNTIME) @Target(ElementType.TYPE)
    public @interface Regional {}

    public interface Action { String run(); }
    public interface Limited { String run(); }

    @Priority(500)
    public static class Regular implements Action {
        public String run() { return "ordinary"; }
    }

    @Alternative
    @Dependent
    public static class Disabled extends Regular {}

    @Alternative @Priority(20)
    @Dependent
    public static class Fallback extends Regular {}

    @Preferred @Priority(20)
    public static class Lower extends Regular {}

    @Regional
    public static class Winner extends Regular {
        private int count;
        public String run() { return "chosen" + ++count; }
    }

    @Typed(Limited.class) @Alternative @Priority(100)
    @Dependent
    public static class Restricted extends Regular implements Limited {
        public String run() { return "limited"; }
    }

    @Inject Action action;
    @Inject Provider<Regular> implementation;
    @Inject Limited limited;

    @Dependent
    public static class Scalars {
        @Produces @Region("counter") static int counter = 17;
        static void disposeCounter(@Disposes @Region("counter") int n) { disposedFields += n; }
        @Produces static boolean enabled = true;
        @Produces private byte small = -117;
        @Produces static char letter() { return '\uff21'; }
        @Produces short delta() { return -23001; }
        @Produces static int size(byte small, short delta) { return small + delta; }
        @Produces static long wide = 4294967301L;
        @Produces float ratio() { return -1.25f; }
        @Produces static double scale(float ratio) { return ratio / 2; }
        @Produces @Region("nullable") static Long nothing() { return null; }
        @Produces @Region("boxed") static Integer limit() { return 12; }
    }

    @Dependent
    public static class ScalarSites {
        final int size;
        final Long wide;
        final Provider<Integer> sizes;
        @Inject boolean enabled;
        @Inject Byte small;
        @Inject char letter;
        @Inject short delta;
        @Inject double scale;
        @Inject @Region("nullable") long zero;
        @Inject @Region("nullable") Provider<Long> nullable;
        @Inject @Region("boxed") int limit;
        private String details;
        @Inject ScalarSites(int size, Long wide, Provider<Integer> sizes) {
            this.size = size;
            this.wide = wide;
            this.sizes = sizes;
        }
        @Inject void configure(long wide, float ratio, Character letter, Double scale) {
            details = wide + ":" + ratio + ":" + (int) letter + ":" + scale;
        }
        String result() {
            return enabled + ":" + small + ":" + (int) letter + ":" + delta + ":" + size
                    + ":" + wide + ":" + scale + ":" + sizes.get() + ":" + limit
                    + ":" + zero + ":" + (nullable.get() == null) + ":" + details;
        }
    }

    @Inject ScalarSites scalars;

    public static class Product<T> {
        private final String text;
        Product(String text) { this.text = text; }
        public String text() { return text; }
    }

    @Dependent
    public static class Ingredients {
        static int destroyed;
        @Produces @Region("base") private String base = "base";
        @Produces @Region("prefix") static final String PREFIX = "prefix";
        static void disposeInteger(@Disposes Product<Integer> product) {
            if (product.text().equals("prefix-integer")) ++disposedIntegers;
        }
        @Produces static Product<Integer> integer(@Region("prefix") String prefix) {
            return new Product<>(prefix + "-integer");
        }
        @PreDestroy void close() { ++destroyed; }
    }

    public interface Meter { int next(); }
    public static class StandardMeter implements Meter, java.io.Serializable {
        private int count;
        public int next() { return ++count; }
    }
    public static class NonSerializableMeter implements Meter {
        public int next() { return 0; }
    }
    public static class StepMeter extends StandardMeter {
        @Override public int next() { return 10 * super.next(); }
    }

    @Dependent
    public static class MeterPart {
        static int destroyed;
        @PreDestroy void stop() { ++destroyed; }
    }

    static int disposedRequests, disposedSessions, disposedIntegers, disposedFields;

    @Dependent public static class Cleanup {
        static int closed;
        @PreDestroy void close() { ++closed; }
    }

    @Dependent public static class RequestMeters {
        private void dispose(Cleanup cleanup, @Disposes @Region("request-meter") Meter meter) {
            if (meter.next() == 3) ++disposedRequests;
        }
        @Produces @RequestScoped @Region("request-meter")
        Meter requestMeter(MeterPart part) { return new StandardMeter(); }
    }

    @ApplicationScoped
    public static class Products {
        @Produces @ApplicationScoped @Region("app-meter")
        static StandardMeter shared = new StepMeter();

        @Produces @SessionScoped @Region("session-meter")
        Meter sessionMeter() { return new StepMeter(); }
        static void disposeSession(@Disposes @Region("session-meter") Meter meter) { ++disposedSessions; }

        @Produces @SessionScoped @Region("invalid-meter")
        Meter invalid() { return new NonSerializableMeter(); }

        @Produces @RequestScoped @Region("null-meter")
        Meter missing() { return null; }

        private int count;
        @Inject @Region("base") String base;
        @Produces @Region("label") private String label(@Region("west") Service service) {
            return base + "-" + service.id() + "-" + ++count;
        }
        @Produces Product<String> text(@Region("label") String label) {
            return new Product<>(label);
        }
    }

    @Inject @Region("app-meter") StandardMeter sharedMeter;
    @Inject @Region("request-meter") Meter requestMeter;
    @Inject @Region("request-meter") Provider<Meter> requestMeters;
    @Inject @Region("session-meter") Meter sessionMeter;
    @Inject @Region("null-meter") Meter missingMeter;
    @Inject @Region("invalid-meter") Meter invalidMeter;

    private String meters() {
        String counters = sharedMeter.next() + ":" + requestMeter.next() + ":"
                + requestMeters.get().next() + ":" + sessionMeter.next() + ":" + MeterPart.destroyed;
        try {
            invalidMeter.next();
            return counters + ":nonserializable";
        } catch (IllegalProductException expected) {
            // The session producer declares an interface and returns an invalid instance.
        }
        try {
            missingMeter.next();
            return counters + ":accepted";
        } catch (IllegalProductException e) {
            return counters + ":rejected";
        }
    }

    @Inject Product<Integer> integer;
    @Inject Product<String> text;
    @Inject Provider<Product<String>> texts;
    @Inject @Region("base") Provider<String> bases;

    private String products() {
        return meters() + "/" + scalars.result() + "/" + integer.text() + "/" + text.text() + "/" + texts.get().text()
                + "/" + bases.get() + "/" + Ingredients.destroyed + "/" + disposedRequests + ":" + Cleanup.closed
                + ":" + disposedSessions + ":" + disposedIntegers + ":" + disposedFields;
    }

    public interface Service { String id(); }
    public interface Special { String id(); }

    @Dependent
    public static class Plain implements Service {
        public String id() { return "plain"; }
    }

    @Region(value = "east", note = "implementation")
    @Dependent
    public static class East implements Service, Special {
        public String id() { return "east"; }
    }

    @Region("west")
    @Dependent
    public static class West implements Service {
        public String id() { return "west"; }
    }

    @Vetoed
    @Dependent
    public static class Hidden implements Service {
        public String id() { return "hidden"; }
    }

    @Dependent
    public static class Part {
        boolean closed;
        @PreDestroy void close() {
            System.out.println("cdi-part-" + closed);
            closed = true;
        }
    }

    @Dependent
    public static class Tool {
        static int created;
        final int id = ++created;
        final Part part;
        @Inject Tool(Part part) { this.part = part; }
        @PreDestroy void close() { System.out.println("cdi-tool-" + part.closed + "-" + id); }
    }

    public interface RequestCounter { int advance(int amount); }

    @RequestScoped
    public abstract static class RequestBase {}

    public static class RequestState extends RequestBase implements RequestCounter {
        static int created;
        static int destroyed;
        private int value;
        private int id;
        @Inject Product<Integer> direct;
        @Inject Provider<Product<Integer>> provider;
        @Inject @Region("counter") int counter;
        @PostConstruct void open() { id = ++created; provider.get(); }
        public int id() { return id; }
        public int advance(int amount) { return value += amount; }
        @PreDestroy void close() { ++destroyed; }
    }

    @RequestScoped
    public static class DispatchState {
        private int visits;
        public int visit() { return ++visits; }
    }

    @Inject DispatchState dispatch;

    public void begin() {
        if (dispatch.visit() != 1) throw new IllegalStateException("stale request");
    }

    @Dependent
    public static class Temporary {
        static int closed;
        boolean released;
        @PreDestroy void release() { released = true; ++closed; }
    }

    @SessionScoped
    public static class SessionState implements java.io.Serializable {
        private static int created;
        private static int destroyed;
        private int id;
        private int count;
        @Inject transient Temporary retained;
        @Inject Provider<Temporary> factory;
        @Inject RequestCounter counter;
        private int atConstruction;
        private int atInjection;
        private int atInit;

        protected SessionState() {}
        @Inject SessionState(@TransientReference Temporary parameter) {
            if (parameter.released) throw new IllegalStateException();
            atConstruction = Temporary.closed;
        }
        @Inject void configure(@TransientReference Temporary parameter, RequestCounter ordinary) {
            if (parameter.released || ordinary == null) throw new IllegalStateException();
            atInjection = Temporary.closed;
        }
        @PostConstruct void init() {
            atInit = Temporary.closed;
            id = ++created;
        }
        public String lifetimes() {
            return atConstruction + ":" + atInjection + ":" + atInit + ":" + retained.released
                    + ":" + (factory != null) + ":" + (counter != null);
        }
        public int id() { return id; }
        public int advance() { return ++count; }
        @PreDestroy void close() { ++destroyed; }
    }

    @Inject SessionState session;
    @Inject Provider<SessionState> sessions;

    private String sessionResult() {
        return session.id() + ":" + session.advance() + ":" + sessions.get().advance()
                + ":" + SessionState.destroyed + ":"
                + SessionScoped.class.getAnnotation(NormalScope.class).passivating()
                + ":" + session.lifetimes();
    }

    @ApplicationScoped
    public static class AppState extends RequestBase {
        @Inject RequestCounter counter;
        private int total;
        public int count() { return ++total; }
        public int step() { return counter.advance(5); }
        @PreDestroy void stop() {
            System.out.println("cdi-app-" + total + "-" + RequestState.destroyed + "-" + SessionState.destroyed);
        }
    }

    @Inject AppState app;
    @Inject Provider<AppState> apps;
    @Inject RequestState request;
    @Inject Provider<RequestState> requests;

    private String scoped() {
        int before = RequestState.created;
        int previous = RequestState.destroyed;
        return before + ":" + previous + ":" + app.count() + ":" + apps.get().count()
                + ":" + request.id() + ":" + requests.get().id()
                + ":" + app.step() + ":" + requests.get().advance(3)
                + ":" + RequestScoped.class.isAnnotationPresent(NormalScope.class)
                + ":" + ApplicationScoped.class.getAnnotation(NormalScope.class).passivating();
    }

    @Inject Tool field;
    @Inject Provider<Tool> tools;
    @PreDestroy void shutdown() {
        System.out.println("cdi-servlet-" + field.part.closed);
        try {
            request.id();
            throw new AssertionError("request bean still active");
        } catch (ContextNotActiveException inactive) {
            ContextException wrapped = new ContextException("closed", inactive);
            ContextException busy = new BusyConversationException(wrapped);
            ContextException missing = new NonexistentConversationException("missing");
            System.out.println("cdi-context-" + (wrapped.getCause() == inactive
                    && "closed".equals(wrapped.getMessage()) && busy.getCause() == wrapped
                    && "missing".equals(missing.getMessage())));
        }
        try {
            requests.get().id();
            throw new AssertionError("provider still active");
        } catch (ContextException inactive) {
            System.out.println("cdi-provider-" + (inactive instanceof ContextNotActiveException));
        }
    }

    @Inject Service implicit;
    @Inject @Default Provider<Service> explicit;
    @Inject @Region(value = "east", note = "caller") Service east;
    @Inject @Any Provider<Special> any;
    @Inject @Region("west") Provider<Service> west;

    private boolean contextTypes() {
        for (Class<?> type : new Class<?>[] {ContextException.class, ContextNotActiveException.class,
                BusyConversationException.class, NonexistentConversationException.class}) {
            if (type.getDeclaredConstructors().length != 4
                    || type.getSuperclass() != (type == ContextException.class
                            ? RuntimeException.class : ContextException.class)) return false;
            try (var stream = type.getResourceAsStream(type.getSimpleName() + ".class")) {
                if (stream == null || stream.read() != 0xca) return false;
            } catch (IOException e) {
                throw new IllegalStateException(e);
            }
        }
        return true;
    }

    public String result() {
        return products() + "/" + action.run() + "/" + implementation.get().run() + "/" + limited.run() + "/"
                + Restricted.class.getAnnotation(Typed.class).value()[0].getSimpleName() + "/"
                + implicit.id() + "/" + explicit.get().id() + "/" + east.id() + "/"
                + any.get().id() + "/" + west.get().id() + "/"
                + Default.class.isAnnotationPresent(Qualifier.class) + "/"
                + Any.class.isAnnotationPresent(Qualifier.class) + "/"
                + Hidden.class.isAnnotationPresent(Vetoed.class) + "/"
                + Dependent.class.isAnnotationPresent(Scope.class) + "/"
                + field.id + "/" + tools.get().id + "/" + scoped() + "/" + dispatch.visit() + "/" + contextTypes() + "/" + sessionResult();
    }

    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        if (request.getDispatcherType() != DispatcherType.ASYNC) {
            begin();
            if (request.getRequestURI().equals("/async")) {
                request.startAsync().dispatch();
                return;
            }
        }
        if (request.getRequestURI().equals("/expired") && request.getSession(false) != null)
            throw new IllegalStateException("expired session still visible");
        String text = result();
        if (request.getRequestURI().equals("/timeout")) request.getSession(false).setMaxInactiveInterval(1);
        if (request.getRequestURI().equals("/rotate")) request.changeSessionId();
        if (request.getRequestURI().equals("/invalidate")) request.getSession(false).invalidate();
        response.getWriter().println(text);
    }
}
