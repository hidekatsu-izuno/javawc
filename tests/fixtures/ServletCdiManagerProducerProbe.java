package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.inject.CreationException;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Producer;
import jakarta.enterprise.inject.spi.ProducerFactory;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiManagerProducerProbe extends HttpServlet {
    @Dependent
    public static class Argument {
        boolean closed;
        @PreDestroy void close() {
            if (closed) throw new AssertionError("argument closed twice");
            closed = true;
        }
    }

    public static class Result {
        final Owner owner;
        final Argument argument;
        boolean disposed;

        Result(Owner owner, Argument argument) {
            this.owner = owner;
            this.argument = argument;
        }
    }

    public static class FieldValue {
        final Owner owner;
        FieldValue(Owner owner) { this.owner = owner; }
    }

    public static class Shared {}

    @Dependent
    public static class Owner {
        boolean closed;
        @Produces private FieldValue field = new FieldValue(this);
        @Produces private static Shared shared = new Shared();

        @Produces private Result make(Argument argument) {
            if (closed || argument.closed) throw new AssertionError("premature destruction");
            return new Result(this, argument);
        }

        void dispose(@Disposes Result value) { value.disposed = true; }

        @PreDestroy void close() {
            if (closed) throw new AssertionError("owner closed twice");
            closed = true;
        }
    }

    @ApplicationScoped
    public static class Normal {
        @Produces private NormalValue normal = new NormalValue();
    }
    public static class NormalValue {}

    @Dependent
    public static class Failing {
        static int destroyed;
        @PreDestroy void close() { destroyed++; }
        @Produces private Integer unchecked() { throw new IllegalStateException("unchecked"); }
        @Produces private Long checked() throws Exception { throw new Exception("checked"); }
    }

    @Inject BeanManager manager;

    @SuppressWarnings("unchecked")
    private void verifyScope() {
        var owner = (Bean<Normal>) manager.resolve(manager.getBeans(Normal.class));
        var field = manager.createAnnotatedType(Normal.class).getFields().iterator().next();
        Producer<NormalValue> producer = manager.getProducerFactory(field, owner).createProducer(null);
        CreationalContext<NormalValue> context = manager.createCreationalContext(null);
        var value = producer.produce(context);
        context.release();
        context = manager.createCreationalContext(null);
        if (value == null || producer.produce(context) != value)
            throw new AssertionError("normal owner");
        context.release();
    }

    @SuppressWarnings("unchecked")
    private void verifyFailure() {
        var owner = (Bean<Failing>) manager.resolve(manager.getBeans(Failing.class));
        int initial = Failing.destroyed;
        for (var method : manager.createAnnotatedType(Failing.class).getMethods()) {
            if (!method.isAnnotationPresent(Produces.class)) continue;
            var producer = manager.getProducerFactory(method, owner).createProducer(null);
            var context = manager.createCreationalContext(null);
            try {
                producer.produce(context);
                throw new AssertionError("expected failure");
            } catch (IllegalStateException e) {
                if (!"unchecked".equals(e.getMessage())) throw e;
            } catch (CreationException e) {
                if (!"checked".equals(e.getCause().getMessage())) throw e;
            }
            context.release();
        }
        if (Failing.destroyed != initial + 2) throw new AssertionError("failed owner release");
    }

    private void verifyMethod(ProducerFactory<Owner> factory) {
        Producer<Result> producer = factory.createProducer(null);
        var points = producer.getInjectionPoints();
        if (points.size() != 1) throw new AssertionError("method points");
        var point = points.iterator().next();
        if (point.getType() != Argument.class || point.getBean() != null
                || !point.getMember().getName().equals("make"))
            throw new AssertionError("parameter");
        CreationalContext<Result> context = manager.createCreationalContext(null);
        Result value = producer.produce(context);
        if (!value.owner.closed || value.argument.closed) throw new AssertionError("owner lifetime");
        producer.dispose(value);
        // Standalone producers do not inherit the managed bean's disposer.
        if (value.disposed || value.argument.closed) throw new AssertionError("dispose");
        context.release();
        if (!value.argument.closed || value.disposed) throw new AssertionError("release");
    }

    @SuppressWarnings("unchecked")
    public String result() {
        Bean<Owner> owner = (Bean<Owner>) manager.resolve(manager.getBeans(Owner.class));
        var type = manager.createAnnotatedType(Owner.class);
        int seen = 0;
        for (var method : type.getMethods()) {
            if (!method.isAnnotationPresent(Produces.class)) continue;
            var invalid = manager.getProducerFactory(method, null);
            try {
                invalid.createProducer(null);
                throw new AssertionError("missing declaring bean");
            } catch (IllegalArgumentException expected) {
                // Non-static members need a declaring bean at producer creation.
            }
            verifyMethod(manager.getProducerFactory(method, owner));
            seen |= 1;
        }
        for (var field : type.getFields()) {
            if (!field.isAnnotationPresent(Produces.class)) continue;
            if (field.isStatic()) {
                Producer<Shared> producer = manager.getProducerFactory(field, null).createProducer(null);
                if (!producer.getInjectionPoints().isEmpty()) throw new AssertionError("static points");
                CreationalContext<Shared> context = manager.createCreationalContext(null);
                Shared value = producer.produce(context);
                if (value != Owner.shared) throw new AssertionError("static field");
                producer.dispose(value);
                context.release();
                seen |= 2;
            } else {
                Producer<FieldValue> producer = manager.getProducerFactory(field, owner).createProducer(null);
                if (!producer.getInjectionPoints().isEmpty()) throw new AssertionError("field points");
                CreationalContext<FieldValue> context = manager.createCreationalContext(null);
                FieldValue value = producer.produce(context);
                if (!value.owner.closed) throw new AssertionError("field owner");
                producer.dispose(value);
                context.release();
                seen |= 4;
            }
        }
        if (seen != 7) throw new AssertionError("missing producers");
        verifyScope();
        verifyFailure();
        return "field method static points dispose release";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
