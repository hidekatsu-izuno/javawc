package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.InjectionException;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.DefinitionException;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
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
public class ServletCdiManagerValidationProbe extends HttpServlet {
    @Qualifier @Retention(RUNTIME)
    public @interface Special {}

    private static int created;
    private static Service observed;
    public interface Service { int value(); }
    public interface Missing {}

    @Dependent public static class Listener {
        void receive(@Observes Service event) { observed = event; }
    }

    @Dependent
    public static class Ordinary implements Service {
        public Ordinary() { ++created; }
        public int value() { return 42; }
    }

    @Dependent @Special
    public static class Other implements Service {
        public Other() { ++created; }
        public int value() { return 0; }
    }

    public static class Plain {
        @Inject Service service;
        @Inject Missing missing;
        @Inject @Any Service ambiguous;
        @Inject BeanManager manager;
        @Inject @Any Instance<Service> instances;
        @Inject @Default Provider<Service> provider;
        @Inject Event<Service> event;
        @Inject InjectionPoint metadata;
        @Inject Instance raw;
    }

    @Inject BeanManager manager;

    private void reject(InjectionPoint point, String reason) {
        try {
            manager.validate(point);
            throw new AssertionError("accepted " + reason);
        } catch (InjectionException expected) {
            if (expected.getMessage() == null || !expected.getMessage().contains(reason))
                throw new AssertionError("wrong validation failure " + reason);
        }
    }

    @SuppressWarnings("unchecked")
    public String result() {
        int fields = 0;
        for (var field : manager.createAnnotatedType(Plain.class).getFields()) {
            String name = field.getJavaMember().getName();
            int before = created;
            if (name.equals("raw")) {
                try {
                    manager.createInjectionPoint(field);
                    throw new AssertionError("raw Instance accepted");
                } catch (IllegalArgumentException expected) {
                    fields |= 1;
                }
                continue;
            }
            var point = manager.createInjectionPoint(field);
            if (name.equals("missing")) {
                reject(point, "Unsatisfied");
                fields |= 2;
            } else if (name.equals("ambiguous")) {
                reject(point, "Ambiguous");
                fields |= 4;
            } else if (name.equals("metadata")) {
                try {
                    manager.validate(point);
                    throw new AssertionError("metadata accepted outside a bean");
                } catch (DefinitionException expected) {
                    fields |= 8;
                }
            } else {
                manager.validate(point);
                if (created != before) throw new AssertionError("validation created a service");
                if (name.equals("service")) {
                    fields |= 16;
                } else if (name.equals("event")) {
                    var context = manager.createCreationalContext(null);
                    var event = (Event<Service>) manager.getInjectableReference(point, context);
                    Service payload = new Service() { public int value() { return 10; } };
                    event.fire(payload);
                    if (observed != payload) throw new AssertionError("event reference");
                    context.release();
                    fields |= 32;
                } else {
                    var context = manager.createCreationalContext(null);
                    Object reference = manager.getInjectableReference(point, context);
                    if (created != before) throw new AssertionError("eager lookup");
                    if (name.equals("manager")) {
                        if (!(reference instanceof BeanManager)) throw new AssertionError("manager");
                        fields |= 64;
                    } else if (name.equals("instances")) {
                        var instances = (Instance<Service>) reference;
                        if (!instances.isAmbiguous() || created != before) throw new AssertionError("instances");
                        fields |= 128;
                    } else if (name.equals("provider")) {
                        var provider = (Provider<Service>) reference;
                        if (provider.get().value() != 42 || created != before + 1)
                            throw new AssertionError("provider");
                        fields |= 256;
                    }
                    context.release();
                    continue;
                }
            }
            if (created != before) throw new AssertionError("unexpected creation");
        }
        if (fields != 511) throw new AssertionError("incomplete validation");
        return "validated unsatisfied ambiguous builtins definitions lazy";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
