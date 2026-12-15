package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.annotation.PreDestroy;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.DefinitionException;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.reflect.ParameterizedType;

@Dependent
@WebServlet("/")
public class ServletCdiSelfBeanProbe extends HttpServlet {
    @Named("managed") @Dependent
    public static class Managed {
        final Bean<Managed> constructor;
        @Inject Bean<Managed> field;
        Bean<Managed> initializer;
        boolean destroyed;

        @PreDestroy void destroy() { destroyed = true; }

        @Inject Managed(Bean<Managed> self) { constructor = self; }

        @Inject void initialize(Bean<Managed> self) { initializer = self; }
    }

    public static class Product {
        final Bean<Product> metadata;
        Product(Bean<Product> metadata) { this.metadata = metadata; }
    }

    @Dependent
    public static class Factory {
        @Named("product") @Produces @Dependent
        static Product make(Bean<Product> self) { return new Product(self); }
    }

    @Inject Instance<Managed> managed;
    @Inject Instance<Product> products;
    @Inject BeanManager manager;
    int requests;

    static void equivalent(Bean<?> a, Bean<?> b) {
        if (a == b || !a.equals(b) || !b.equals(a) || a.hashCode() != b.hashCode())
            throw new AssertionError("bean metadata identity");
    }

    void verify(Bean<?> bean, Class<?> owner, Class<?> type, String name, int count) {
        if (bean.getBeanClass() != owner || bean.getScope() != Dependent.class
                || !name.equals(bean.getName()) || bean.isAlternative()
                || !bean.getTypes().contains(type) || !bean.getTypes().contains(Object.class))
            throw new AssertionError("attributes " + name);
        equivalent(manager.resolve(manager.getBeans(type)), bean);
        if (bean.getInjectionPoints().size() != count)
            throw new AssertionError("injection point count " + name);
        for (var site : bean.getInjectionPoints()) {
            manager.validate(site);
            Bean<?> supplied = reference(site, site.getBean());
            equivalent(site.getBean(), supplied);
            equivalent(supplied, bean);
            var signature = (ParameterizedType) site.getType();
            if (!site.getBean().equals(bean) || site.getMember().getDeclaringClass() != owner
                    || signature.getRawType() != Bean.class || signature.getActualTypeArguments()[0] != type)
                throw new AssertionError("metadata injection point " + name);
        }
    }

    Bean<?> reference(InjectionPoint site, Bean<?> owner) {
        var context = manager.createCreationalContext(owner);
        try {
            return (Bean<?>) manager.getInjectableReference(site, context);
        } finally {
            context.release();
        }
    }

    void verifyOwner(InjectionPoint site, Bean<?> wrapper) {
        var producer = manager.resolve(manager.getBeans(Product.class));
        var metadata = reference(site, producer);
        equivalent(producer, metadata);
        if (metadata.equals(wrapper) || reference(site, wrapper) != wrapper)
            throw new AssertionError("context owner");
        try {
            reference(site, null);
            throw new AssertionError("missing context owner");
        } catch (IllegalArgumentException expected) {}
    }

    void verifyContexts(Bean<?> wrapper) {
        for (var site : wrapper.getInjectionPoints()) {
            if (site.getAnnotated() instanceof AnnotatedField<?> field) {
                verifyOwner(site, wrapper);
                var unowned = manager.createInjectionPoint(field);
                if (unowned.getBean() != null) throw new AssertionError("unexpected bean");
                try {
                    manager.validate(unowned);
                    throw new AssertionError("validated unowned metadata");
                } catch (DefinitionException expected) {}
                verifyOwner(unowned, wrapper);
                return;
            }
        }
        throw new AssertionError("missing field");
    }

    void verifyLifecycle(Bean<Managed> bean) {
        var context = manager.createCreationalContext(bean);
        var created = bean.create(context);
        if (!bean.equals(created.field) || created.destroyed)
            throw new AssertionError("metadata create");
        bean.destroy(created, context);
        if (!created.destroyed) throw new AssertionError("metadata destroy");

        var dependent = manager.getContext(Dependent.class);
        var owner = manager.createCreationalContext(bean);
        var another = dependent.get(bean, owner);
        if (another == created || !bean.equals(another.field) || dependent.get(bean) != null)
            throw new AssertionError("dependent metadata lookup");
        owner.release();
        if (another.destroyed) throw new AssertionError("unexpected destruction");
        bean.destroy(another, owner);
        if (!another.destroyed) throw new AssertionError("dependent metadata destroy");
    }

    public String result() {
        Managed first = managed.get();
        Managed second = managed.get();
        if (first == second) throw new AssertionError("managed identity");
        equivalent(first.constructor, first.field);
        equivalent(first.field, first.initializer);
        equivalent(first.field, second.field);
        verify(first.field, Managed.class, Managed.class, "managed", 3);
        Product left = products.get();
        Product right = products.get();
        if (left == right) throw new AssertionError("producer identity");
        equivalent(left.metadata, right.metadata);
        verify(left.metadata, Factory.class, Product.class, "product", 1);
        verifyContexts(first.field);
        verifyLifecycle(first.constructor);
        return "self bean " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
