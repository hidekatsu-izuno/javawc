package probe;

import jakarta.annotation.PreDestroy;
import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.event.ObservesAsync;
import jakarta.enterprise.event.Reception;
import jakarta.enterprise.event.TransactionPhase;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.EventContext;
import jakarta.enterprise.inject.spi.EventMetadata;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.inject.spi.ObserverMethod;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerObserversProbe extends HttpServlet {
    @Qualifier @Retention(RUNTIME)
    public @interface Flavor { String value(); }

    public static class Parent {}
    @Flavor("mint") public static class Message extends Parent {}
    @Flavor("apple") public static class Other {}

    private static int created, destroyed, calls;

    static class Delivery implements EventContext<Message>, EventMetadata {
        final Message message;
        Delivery(Message message) { this.message = message; }
        public Message getEvent() { return message; }
        public EventMetadata getMetadata() { return this; }
        public InjectionPoint getInjectionPoint() { return null; }
        public java.lang.reflect.Type getType() { return Message.class; }
        public java.util.Set<java.lang.annotation.Annotation> getQualifiers() {
            return java.util.Set.of(Message.class.getAnnotation(Flavor.class));
        }
    }

    public abstract static class Inherited<T> {
        void all(@Observes(during = TransactionPhase.AFTER_SUCCESS) @Any @Priority(12) T payload) { calls += 1; }
    }

    @Dependent public static class Listener extends Inherited<Parent> {
        public Listener() { ++created; }
        void mint(@Observes @Priority(55) @Flavor("mint") Message payload, EventMetadata metadata) {
            if (metadata != null || payload == null)
                throw new AssertionError("event context");
            calls += 10;
        }
        void later(@ObservesAsync Message payload) { calls += 100; }
        @PreDestroy void close() { ++destroyed; }
    }

    @Inject BeanManager manager;

    public String result() {
        Message payload = new Message();
        var mint = Message.class.getAnnotation(Flavor.class);
        var apple = Other.class.getAnnotation(Flavor.class);
        int start = created;
        if (manager.resolveObserverMethods(payload).size() != 2
                || manager.resolveObserverMethods(payload, apple).size() != 2
                || !manager.resolveObserverMethods(new Other()).isEmpty())
            throw new AssertionError("observer selection");
        var observers = manager.resolveObserverMethods(payload, mint);
        if (observers.size() != 3 || created != start)
            throw new AssertionError("eager or incomplete resolution");
        int seen = 0;
        for (ObserverMethod<? super Message> observer : observers) {
            if (observer.getBeanClass() != Listener.class || observer.getDeclaringBean() == null
                    || observer.getDeclaringBean().getBeanClass() != Listener.class
                    || observer.getReception() != Reception.ALWAYS
                    || observer.getTransactionPhase() != (observer.getObservedType() == Parent.class
                        ? TransactionPhase.AFTER_SUCCESS : TransactionPhase.IN_PROGRESS))
                throw new AssertionError("observer metadata");
            int delta;
            var qualifiers = observer.getObservedQualifiers();
            if (observer.getObservedType() == Parent.class) {
                if (observer.isAsync() || observer.getPriority() != 12 || qualifiers.size() != 1
                        || qualifiers.iterator().next().annotationType() != Any.class)
                    throw new AssertionError("parent observer");
                seen |= 1;
                delta = 1;
            } else if (observer.getObservedType() != Message.class) {
                throw new AssertionError("unexpected observed type");
            } else if (observer.isAsync()) {
                if (observer.getPriority() != 2500 || !qualifiers.isEmpty())
                    throw new AssertionError("async observer");
                seen |= 2;
                delta = 100;
            } else {
                if (observer.getPriority() != 55 || qualifiers.size() != 1
                        || !((Flavor) qualifiers.iterator().next()).value().equals("mint"))
                    throw new AssertionError("qualified observer");
                seen |= 4;
                delta = 10;
            }
            int before = calls;
            if (delta == 10) {
                @SuppressWarnings("unchecked")
                var typed = (ObserverMethod<Message>) observer;
                typed.notify(new Delivery(payload));
            } else {
                observer.notify(payload);
            }
            if (calls != before + delta || created != ++start || destroyed != start)
                throw new AssertionError("individual notification or dependent cleanup");
        }
        if (seen != 7) throw new AssertionError("missing observer");
        return "lazy sync async qualifiers direct";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
