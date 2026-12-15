package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.ParameterizedType;

@Dependent
@WebServlet("/")
public class ServletCdiManagerCurrentPointProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Slot { @Nonbinding String value(); }

    @Dependent @Slot("managed")
    public static class Managed {
        @Inject InjectionPoint point;
        int closed;
        @PreDestroy void close() { closed++; }
    }

    public static class Product {
        final InjectionPoint point;
        int closed;
        Product(InjectionPoint point) { this.point = point; }
    }

    @Dependent public static class Factory {
        @Produces @Slot("producer")
        static Product make(InjectionPoint point) { return new Product(point); }
        static void dispose(@Disposes @Slot("dispose") Product value) { value.closed++; }
    }

    @Dependent public static class Owner {
        @Inject @Slot("direct") Managed direct;
        @Inject @Slot("product") transient Product product;
        @Inject @Slot("managedProvider") transient Provider<Managed> managedProvider;
        @Inject @Slot("productInstance") Instance<Product> productInstance;
        @Inject @Slot("managedInstance") Instance<Managed> managedInstance;
        @Inject @Slot("productProvider") transient Provider<Product> productProvider;
    }

    public static class Lookup {
        @Inject @Any Instance<Object> items;
    }

    @Inject BeanManager manager;
    int requests;

    int closed(Object value) {
        return value instanceof Managed managed ? managed.closed : ((Product) value).closed;
    }

    void check(InjectionPoint source) {
        var context = manager.createCreationalContext(source.getBean());
        Object ref = manager.getInjectableReference(source, context);
        boolean lazy = ref instanceof Provider<?>;
        Object value = lazy ? ((Provider<?>) ref).get() : ref;
        InjectionPoint point = value instanceof Managed managed ? managed.point : ((Product) value).point;
        String name = source.getMember().getName();
        if (point == null || point.getMember() != source.getMember()
                || point.getAnnotated() != source.getAnnotated())
            throw new AssertionError("lost source " + name);
        if (lazy) {
            var declared = (ParameterizedType) point.getAnnotated().getBaseType();
            if (declared.getActualTypeArguments()[0] != point.getType())
                throw new AssertionError("wrong lookup type " + name);
        }
        if (point.getType() != value.getClass() || point.getBean() != source.getBean()
                || !point.getMember().getName().equals(name) || point.isTransient() != source.isTransient()
                || point.isDelegate() || point.getQualifiers().size() != 1
                || !((Slot) point.getQualifiers().iterator().next()).value().equals(name))
            throw new AssertionError("wrong metadata " + name);
        if (closed(value) != 0) throw new AssertionError("premature disposal " + name);
        context.release();
        if (closed(value) != 1) throw new AssertionError("missing disposal " + name);
    }

    @SuppressWarnings("unchecked")
    void checkSelection() {
        var field = manager.createAnnotatedType(Lookup.class).getFields().iterator().next();
        var source = manager.createInjectionPoint(field);
        var context = manager.createCreationalContext(null);
        var items = (Instance<Object>) manager.getInjectableReference(source, context);
        var slot = Managed.class.getAnnotation(Slot.class);
        Managed value = items.select(Managed.class, slot).get();
        var point = value.point;
        if (point.getAnnotated() != field || point.getMember() != source.getMember()
                || point.getBean() != null || point.getType() != Managed.class
                || point.getQualifiers().size() != 2 || !point.getQualifiers().contains(slot)
                || source.getQualifiers().size() != 1)
            throw new AssertionError("selected site");
        context.release();
        if (value.closed != 1) throw new AssertionError("selected disposal");
    }

    void checkStandalone() {
        Slot slot = Managed.class.getAnnotation(Slot.class);
        var selected = manager.createInstance().select(Managed.class, slot);
        Managed value = selected.get();
        var point = value.point;
        if (point == null || point.getBean() != null || point.getMember() != null
                || point.getAnnotated() != null || point.getType() != Managed.class
                || point.isDelegate() || point.isTransient() || point.getQualifiers().size() != 1
                || !point.getQualifiers().contains(slot))
            throw new AssertionError("standalone selection");
        selected.destroy(value);
        if (value.closed != 1) throw new AssertionError("standalone disposal");

        var bean = manager.resolve(manager.getBeans(Managed.class, slot));
        var context = manager.createCreationalContext(bean);
        Managed direct = (Managed) manager.getReference(bean, Managed.class, context);
        if (direct.point != null) throw new AssertionError("unexpected injection point");
        context.release();
        if (direct.closed != 1) throw new AssertionError("direct disposal");
    }

    public String result() {
        checkStandalone();
        checkSelection();
        int count = 0;
        var bean = manager.resolve(manager.getBeans(Owner.class));
        for (var point : bean.getInjectionPoints()) {
            if (point.getBean() == null) throw new AssertionError("missing bean");
            check(point);
            count++;
        }
        for (var field : manager.createAnnotatedType(Owner.class).getFields()) {
            var point = manager.createInjectionPoint(field);
            if (point.getBean() != null) throw new AssertionError("unexpected bean");
            check(point);
            count++;
        }
        if (count != 12) throw new AssertionError("incomplete coverage");
        return "manager current injection point " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
