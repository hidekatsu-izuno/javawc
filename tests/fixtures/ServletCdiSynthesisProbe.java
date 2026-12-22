package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.build.compatible.spi.BeanInfo;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.enterprise.inject.build.compatible.spi.Parameters;
import jakarta.enterprise.inject.build.compatible.spi.Registration;
import jakarta.enterprise.inject.build.compatible.spi.Synthesis;
import jakarta.enterprise.inject.build.compatible.spi.SyntheticBeanCreator;
import jakarta.enterprise.inject.build.compatible.spi.SyntheticComponents;
import jakarta.enterprise.inject.build.compatible.spi.Validation;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiSynthesisProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Marker {}

    public interface Service { String value(); }

    @jakarta.decorator.Decorator @jakarta.annotation.Priority(10)
    public static class MarkerDecorator implements Service {
        @Inject @jakarta.decorator.Delegate @Marker Service delegate;
        public String value() { return "wrapped(" + delegate.value() + ")"; }
    }

    @Dependent public static class Plain implements Service {
        public String value() { return "plain"; }
    }

    public static class Impl implements Service {
        private final String text;
        Impl(String text) { this.text = text; }
        public String value() { return text; }
    }

    public static class Creator implements SyntheticBeanCreator<Impl> {
        public Impl create(Instance<Object> lookup, Parameters params) {
            if (!lookup.select(Plain.class).get().value().equals("plain"))
                throw new AssertionError("synthetic creator lookup");
            return new Impl(params.get("key", String.class) + "-"
                    + params.get("missing", String.class, "fallback"));
        }
    }

    public static class Counter {
        private int count;
        public int next() { return ++count; }
    }

    public static class CounterCreator implements SyntheticBeanCreator<Counter> {
        public Counter create(Instance<Object> lookup, Parameters params) {
            return new Counter();
        }
    }

    public static class Extension implements BuildCompatibleExtension {
        private boolean ordinary, synthesized;
        private BeanInfo registered;

        @Registration(types = Service.class)
        public void register(BeanInfo bean, Messages messages) {
            if (bean.declaringClass().name().equals("probe.ServletCdiSynthesisProbe$MarkerDecorator")) return;
            if (bean.isClassBean()) {
                if (ordinary || synthesized || bean.isSynthetic())
                    throw new AssertionError("ordinary registration order");
                ordinary = true;
                messages.info("synthesis-ordinary");
                return;
            }
            if (!synthesized || registered != null
                    || bean.isProducerMethod() || bean.isProducerField()
                    || !bean.declaringClass().name().equals("probe.ServletCdiSynthesisProbe$Impl")
                    || !bean.scope().name().equals("jakarta.enterprise.context.Dependent")
                    || !bean.name().equals("generated"))
                throw new AssertionError("synthetic metadata");
            registered = bean;
            if (bean.isSynthetic()) messages.info("synthesis-synthetic");
            messages.info("synthesis-registered");
        }

        @Synthesis public void synthesize(SyntheticComponents components, Messages messages) {
            if (!ordinary || synthesized) throw new AssertionError("synthesis order");
            synthesized = true;
            components.addBean(Impl.class).type(Service.class).type(Impl.class).scope(Dependent.class)
                    .qualifier(Marker.class).name("generated")
                    .withParam("key", "text").createWith(Creator.class);
            components.addBean(Counter.class).type(Counter.class).scope(ApplicationScoped.class)
                    .createWith(CounterCreator.class);
            messages.info("synthesis-defined");
        }

        @Validation public void validate(Messages messages) {
            if (registered == null || !"generated".equals(registered.name()))
                messages.error("missing synthetic registration");
            else messages.info("synthesis-validated");
        }
    }

    @Inject Service plain;
    @Inject @Marker Service generated;
    @Inject @Marker Impl concrete;
    @Inject @Marker Instance<Service> generatedLookup;
    @Inject Counter counter;

    public String result() {
        Service next = generatedLookup.get();
        if (next == generated || !generated.value().equals(next.value())
                || !generated.value().equals(concrete.value()))
            throw new AssertionError("expected a fresh dependent instance");
        return plain.value() + "/" + generated.value() + "/" + counter.next();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
