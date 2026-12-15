package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.AnnotatedParameter;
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
public class ServletCdiCurrentPointProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Slot {
        @Nonbinding String value();
    }

    public static class Product {
        final InjectionPoint point;
        Product(InjectionPoint point) { this.point = point; }
    }

    @Dependent @Slot("managed")
    public static class Managed {
        @Inject InjectionPoint point;
    }

    public static class Pair {
        final Product nested;
        final InjectionPoint point;
        Pair(Product nested, InjectionPoint point) {
            this.nested = nested;
            this.point = point;
        }
    }

    @Dependent public static class Factory {
        @Produces @Dependent @Slot("producer")
        static Product make(InjectionPoint point) {
            return new Product(point);
        }

        @Produces @Dependent @Slot("pair")
        static Pair pair(@Slot("nested") Product product, InjectionPoint point) {
            return new Pair(product, point);
        }
    }

    @Dependent public static class Owner {
        @Inject @Slot("field") transient Product field;
        @Inject @Slot("managedField") Managed managed;
        @Inject @Slot("outer") Pair outer;
        @Inject @Slot("provider") transient Provider<Product> provider;
        @Inject @Slot("instances") Instance<Managed> instances;
        final Provider<Managed> lazy;
        Instance<Product> products;
        final Managed first;
        final Product second;
        Product initialized;
        Managed last;

        @Inject Owner(@Slot("first") Managed first, @Slot("second") Product second,
                      @Slot("lazy") Provider<Managed> lazy) {
            this.lazy = lazy;
            this.first = first;
            this.second = second;
        }

        @Inject void configure(@Slot("initialized") Product initialized, @Slot("last") Managed last,
                               @Slot("products") Instance<Product> products) {
            this.products = products;
            this.initialized = initialized;
            this.last = last;
        }
    }

    @Inject Owner owner;
    int requests;

    static void check(InjectionPoint point, Class<?> bean, Class<?> type, String name,
                      int index, String label, boolean trans) {
        check(point, bean, type, name, index, label, trans, null);
    }

    static void check(InjectionPoint point, Class<?> bean, Class<?> type, String name,
                      int index, String label, boolean trans, Class<?> wrapper) {
        if (point == null || point.getBean().getBeanClass() != bean || point.getType() != type
                || point.getMember().getDeclaringClass() != bean || !point.getMember().getName().equals(name)
                || point.isDelegate() || point.isTransient() != trans)
            throw new AssertionError("wrong injection site " + label);
        var annotated = point.getAnnotated();
        // Lazy lookup exposes the payload as the injection type, while the
        // annotated member still describes the original parameterized site.
        if (wrapper == null) {
            if (annotated.getBaseType() != type) throw new AssertionError("base type " + label);
        } else {
            var base = (ParameterizedType) annotated.getBaseType();
            if (base.getRawType() != wrapper || base.getActualTypeArguments()[0] != type)
                throw new AssertionError("generic site " + label);
        }
        if (!annotated.getAnnotation(Slot.class).value().equals(label)
                || point.getQualifiers().size() != 1
                || !((Slot) point.getQualifiers().iterator().next()).value().equals(label))
            throw new AssertionError("wrong qualifier " + label);
        if (index < 0) {
            if (!(annotated instanceof AnnotatedField<?>)) throw new AssertionError("field " + label);
        } else if (((AnnotatedParameter<?>) annotated).getPosition() != index) {
            throw new AssertionError("position " + label);
        }
    }

    public String result() {
        check(owner.field.point, Owner.class, Product.class, "field", -1, "field", true);
        check(owner.managed.point, Owner.class, Managed.class, "managed", -1, "managedField", false);
        check(owner.first.point, Owner.class, Managed.class, Owner.class.getName(), 0, "first", false);
        check(owner.second.point, Owner.class, Product.class, Owner.class.getName(), 1, "second", false);
        check(owner.initialized.point, Owner.class, Product.class, "configure", 0, "initialized", false);
        check(owner.last.point, Owner.class, Managed.class, "configure", 1, "last", false);
        check(owner.outer.nested.point, Factory.class, Product.class, "pair", 0, "nested", false);
        check(owner.outer.point, Owner.class, Pair.class, "outer", -1, "outer", false);
        var left = owner.provider.get();
        var right = owner.products.get();
        var again = owner.provider.get();
        if (left == right || left == again || right == again) throw new AssertionError("dependent reuse");
        check(left.point, Owner.class, Product.class, "provider", -1, "provider", true, Provider.class);
        check(owner.instances.get().point, Owner.class, Managed.class, "instances", -1, "instances", false, Instance.class);
        check(owner.lazy.get().point, Owner.class, Managed.class, Owner.class.getName(), 2, "lazy", false, Provider.class);
        check(right.point, Owner.class, Product.class, "configure", 2, "products", false, Instance.class);
        check(again.point, Owner.class, Product.class, "provider", -1, "provider", true, Provider.class);
        check(owner.products.iterator().next().point, Owner.class, Product.class, "configure", 2, "products", false, Instance.class);
        // BEGIN CDI 4
        try (var handle = owner.products.getHandle()) {
            check(handle.get().point, Owner.class, Product.class, "configure", 2, "products", false, Instance.class);
        }
        // END CDI 4
        return "current injection point " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
