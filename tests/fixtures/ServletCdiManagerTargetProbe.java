package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.inject.CreationException;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.InjectionTarget;
import jakarta.enterprise.inject.spi.Unmanaged;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiManagerTargetProbe extends HttpServlet {
    @Dependent
    public static class Service {
        boolean closed;

        @PreDestroy void close() {
            if (closed) throw new AssertionError("duplicate close");
            closed = true;
        }
    }

    // No bean-defining annotation. The caller controls each lifecycle phase.
    public static class Plain {
        @Inject private Service field;
        private Service argument;
        private int stage;

        public Plain() { stage = 1; }

        @Inject private void initialize(Service service) {
            if (stage != 1 || field == null || service == null || field == service)
                throw new AssertionError("initializer");
            argument = service;
            stage = 2;
        }

        @PostConstruct private void start() {
            if (stage != 2) throw new AssertionError("postConstruct");
            stage = 3;
        }

        @PreDestroy private void stop() {
            if (stage != 3 || field.closed || argument.closed) throw new AssertionError("preDestroy");
            stage = 4;
        }
    }

    public static class Constructed {
        final Service first;
        final Service second;

        public Constructed() { throw new AssertionError("wrong constructor"); }

        @Inject private Constructed(Service first, Service second) {
            this.first = first;
            this.second = second;
        }
    }

    public static class Parent {
        @Inject private Service parentField;
        int stage;
        int overrides;

        @Inject private void initialize(Service value) {
            if (stage != 0 || parentField == null || value == null || ((Child) this).childField != null)
                throw new AssertionError("parent injection order");
            stage = 1;
        }

        @Inject protected void replaced(Service value) { throw new AssertionError("parent override"); }
        @Inject protected void suppressed(Service value) { throw new AssertionError("parent suppressed"); }

        @PostConstruct private void start() {
            if (stage != 2 || overrides != 1) throw new AssertionError("parent postConstruct");
            stage = 3;
        }

        @PreDestroy private void stop() {
            if (stage != 4) throw new AssertionError("parent preDestroy");
            stage = 5;
        }
    }

    public static class Child extends Parent {
        @Inject private Service childField;

        @Inject private void initialize(Service value) {
            if (stage != 1 || childField == null || value == null) throw new AssertionError("child injection order");
            stage = 2;
        }

        @Override @Inject protected void replaced(Service value) {
            if (stage == 0 || childField == null || value == null) throw new AssertionError("child override");
            overrides++;
        }

        @Override protected void suppressed(Service value) { throw new AssertionError("child suppressed"); }

        @PostConstruct private void start() {
            if (stage != 3) throw new AssertionError("child postConstruct");
            stage = 4;
        }

        @PreDestroy private void stop() {
            if (stage != 5) throw new AssertionError("child preDestroy");
            stage = 6;
        }
    }

    public static class Multiple {
        @Inject public Multiple() {}
        @Inject public Multiple(Service value) {}
    }

    public static class FinalField {
        @Inject final Service value = null;
    }

    public static class Manual {
        @Inject Service value;
        public Manual(int ignored) {}
    }

    @Inject BeanManager manager;

    private void invalid(Class<?> type) {
        var factory = manager.getInjectionTargetFactory(manager.createAnnotatedType(type));
        try {
            factory.createInjectionTarget(null);
            throw new AssertionError(type.getName());
        } catch (IllegalArgumentException expected) {
            // Rejected at target creation, before an instance is requested.
        }
    }

    private void validation() {
        invalid(Multiple.class);
        invalid(FinalField.class);
        var target = manager.getInjectionTargetFactory(manager.createAnnotatedType(Manual.class))
                .createInjectionTarget(null);
        CreationalContext<Manual> context = manager.createCreationalContext(null);
        try {
            target.produce(context);
            throw new AssertionError("no constructor");
        } catch (CreationException expected) {
            // This target can still inject an externally constructed instance.
        }
        Manual instance = new Manual(0);
        target.inject(instance, context);
        if (instance.value == null || instance.value.closed) throw new AssertionError("manual instance");
        target.dispose(instance);
        context.release();
        if (!instance.value.closed) throw new AssertionError("manual release");
    }

    private void hierarchy() {
        var type = manager.createAnnotatedType(Child.class);
        var target = manager.getInjectionTargetFactory(type).createInjectionTarget(null);
        var points = target.getInjectionPoints();
        if (points.size() != 5) throw new AssertionError("inherited points " + points.size());
        CreationalContext<Child> context = manager.createCreationalContext(null);
        Child value = target.produce(context);
        target.inject(value, context);
        target.postConstruct(value);
        target.preDestroy(value);
        if (value.stage != 6) throw new AssertionError("hierarchy");
        target.dispose(value);
        context.release();
    }

    private void constructorInjection() {
        var type = manager.createAnnotatedType(Constructed.class);
        var target = manager.getInjectionTargetFactory(type).createInjectionTarget(null);
        if (target.getInjectionPoints().size() != 2) throw new AssertionError("constructor points");
        var unmanaged = new Unmanaged<>(manager, Constructed.class).newInstance();
        var value = unmanaged.produce().inject().postConstruct().get();
        if (value.first == value.second || value.first.closed || value.second.closed)
            throw new AssertionError("constructor arguments");
        unmanaged.preDestroy().dispose();
        if (!value.first.closed || !value.second.closed) throw new AssertionError("constructor release");
    }

    private void exercise(InjectionTarget<Plain> target, boolean manual) {
        CreationalContext<Plain> context = manager.createCreationalContext(null);
        Plain instance = manual ? new Plain() : target.produce(context);
        if (instance.stage != 1 || instance.field != null || instance.argument != null)
            throw new AssertionError("produce");
        target.inject(instance, context);
        if (instance.stage != 2) throw new AssertionError("inject");
        target.postConstruct(instance);
        if (instance.stage != 3) throw new AssertionError("start");
        target.preDestroy(instance);
        if (instance.stage != 4) throw new AssertionError("stop");
        target.dispose(instance);
        if (instance.field.closed || instance.argument.closed) throw new AssertionError("early release");
        context.release();
        if (!instance.field.closed || !instance.argument.closed) throw new AssertionError("release");
    }

    public String result() {
        var type = manager.createAnnotatedType(Plain.class);
        var target = manager.getInjectionTargetFactory(type).createInjectionTarget(null);
        int seen = 0;
        var points = target.getInjectionPoints();
        for (var point : points) {
            if (point.getBean() != null || point.getType() != Service.class)
                throw new AssertionError("point metadata");
            String name = point.getMember().getName();
            if (name.equals("field")) seen |= 1;
            if (name.equals("initialize")) seen |= 2;
        }
        if (points.size() != 2 || seen != 3) throw new AssertionError("points");
        exercise(target, false);
        exercise(target, true);
        constructorInjection();
        hierarchy();
        validation();
        return "points produce manual inject callbacks release";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
