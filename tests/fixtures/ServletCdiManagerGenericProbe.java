package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.EventMetadata;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.reflect.ParameterizedType;
import java.lang.annotation.Retention;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerGenericProbe extends HttpServlet {
    private static int created, received;
    private static Payload<String> observed;

    public interface Service<T> { T value(); }

    @Qualifier @Retention(RUNTIME)
    public @interface Flavor { String value(); }

    @Dependent @Flavor("other")
    public static class Other implements Service<String> {
        public Other() { ++created; }
        public String value() { return "other"; }
    }

    @Dependent public static class Text implements Service<String> {
        public Text() { ++created; }
        public String value() { return "text"; }
    }

    @Dependent public static class Number implements Service<Integer> {
        public Number() { ++created; }
        public Integer value() { return 42; }
    }

    public static class Payload<T> {}

    @Dependent public static class Listener {
        void text(@Observes Payload<String> event, EventMetadata metadata) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getRawType() != Payload.class || type.getActualTypeArguments()[0] != String.class)
                throw new AssertionError("event metadata");
            observed = event;
            ++received;
        }

        void number(@Observes Payload<Integer> event) {
            throw new AssertionError("wrong observer");
        }
    }

    public static class Plain {
        @Inject Instance<Service<String>> instances;
        @Inject Provider<Service<Integer>> provider;
        @Inject Event<Payload<String>> event;
        @Inject Instance<Service<?>> all;
        @Inject @Flavor("other") Instance<Service<String>> qualified;
    }

    @Inject BeanManager manager;

    @SuppressWarnings("unchecked")
    public String result() {
        int fields = 0;
        for (var field : manager.createAnnotatedType(Plain.class).getFields()) {
            String name = field.getJavaMember().getName();
            int before = created;
            var point = manager.createInjectionPoint(field);
            manager.validate(point);
            var context = manager.createCreationalContext(null);
            Object reference = manager.getInjectableReference(point, context);
            if (created != before) throw new AssertionError("eager lookup");
            if (name.equals("instances")) {
                var instances = (Instance<Service<String>>) reference;
                if (!instances.isResolvable() || created != before)
                    throw new AssertionError("generic selection");
                if (!instances.get().value().equals("text") || created != before + 1)
                    throw new AssertionError("instance");
                fields |= 1;
            } else if (name.equals("provider")) {
                var provider = (Provider<Service<Integer>>) reference;
                if (provider.get().value() != 42 || created != before + 1)
                    throw new AssertionError("provider");
                fields |= 2;
            } else if (name.equals("event")) {
                var event = (Event<Payload<String>>) reference;
                var payload = new Payload<String>();
                int previous = received;
                event.fire(payload);
                if (observed != payload || received != previous + 1 || created != before)
                    throw new AssertionError("generic event");
                fields |= 4;
            } else if (name.equals("all")) {
                if (!((Instance<?>) reference).isAmbiguous() || created != before)
                    throw new AssertionError("wildcard selection");
                fields |= 8;
            } else if (name.equals("qualified")) {
                var selected = (Instance<Service<String>>) reference;
                if (!selected.isResolvable() || !selected.get().value().equals("other"))
                    throw new AssertionError("qualified generic selection");
                fields |= 16;
            }
            context.release();
        }
        if (fields != 31) throw new AssertionError("missing injection point");
        return "instance provider lazy event metadata";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
