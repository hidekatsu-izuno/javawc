package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.Annotated;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.inject.spi.ProcessInjectionPoint;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Member;
import java.lang.reflect.Type;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionPointReplacementProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Original {}

    public interface Service {}
    @Dependent @Original public static class First implements Service {}
    @Dependent public static class Second implements Service {
        int released;
        @jakarta.annotation.PreDestroy void close() { released++; }
    }

    public static class Product {
        final Service argument;
        Product(Service argument) { this.argument = argument; }
    }

    @Dependent public static class Owner {
        @Inject @Original private Service field;
        final Service constructor;
        Service initializer;
        @Inject Owner(@Original Service service) { constructor = service; }
        @Inject void initialize(@Original Service service) { initializer = service; }
        @Produces Product make(@Original Service service) { return new Product(service); }
    }

    public static class Redirect implements InjectionPoint {
        final InjectionPoint source;
        Redirect(InjectionPoint source) { this.source = source; }
        @Override public Type getType() { return source.getType(); }
        @Override public Set<Annotation> getQualifiers() { return Set.of(Default.Literal.INSTANCE); }
        @Override public Annotated getAnnotated() { return source.getAnnotated(); }
        @Override public Bean<?> getBean() { return source.getBean(); }
        @Override public Member getMember() { return source.getMember(); }
        @Override public boolean isDelegate() { return source.isDelegate(); }
        @Override public boolean isTransient() { return source.isTransient(); }
    }

    public static class Registered implements Extension {
        int replacements;
        int requests;

        void point(@Observes ProcessInjectionPoint<Owner, Service> event) {
            InjectionPoint source = event.getInjectionPoint();
            if (!source.getAnnotated().isAnnotationPresent(Original.class))
                throw new AssertionError("missing original qualifier");
            Redirect point = new Redirect(source);
            event.setInjectionPoint(point);
            if (event.getInjectionPoint() != point) throw new AssertionError("replacement identity");
            replacements++;
        }
    }

    @Inject BeanManager manager;
    @Inject Owner owner;
    @Inject Product product;
    @Inject @Original Service unchanged;

    void checkPoints(Class<?> type, int expected) {
        var bean = manager.resolve(manager.getBeans(type));
        var points = bean.getInjectionPoints();
        if (points.size() != expected) throw new AssertionError("injection point count");
        for (var point : points) {
            if (point.getBean() != bean || point.getType() != Service.class
                    || !point.getAnnotated().isAnnotationPresent(Original.class)
                    || point.getQualifiers().size() != 1
                    || point.getQualifiers().iterator().next().annotationType() != Default.class)
                throw new AssertionError("injection point metadata");
        }
    }

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        if (ext.replacements != 4 || !(unchanged instanceof First))
            throw new AssertionError("declaring class filter");
        if (!(owner.field instanceof Second) || !(owner.constructor instanceof Second)
                || !(owner.initializer instanceof Second) || !(product.argument instanceof Second))
            throw new AssertionError("injected dependencies");
        var bean = manager.resolve(manager.getBeans(Owner.class));
        var context = manager.createCreationalContext(bean);
        var other = (Owner) manager.getReference(bean, Owner.class, context);
        if (other == owner || ((Second) other.field).released != 0)
            throw new AssertionError("premature release");
        context.release();
        if (((Second) other.field).released != 1 || ((Second) other.constructor).released != 1
                || ((Second) other.initializer).released != 1 || ((Second) owner.field).released != 0)
            throw new AssertionError("dependent lifecycle");
        checkPoints(Owner.class, 3);
        checkPoints(Product.class, 1);
        return "extension point replacement " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
