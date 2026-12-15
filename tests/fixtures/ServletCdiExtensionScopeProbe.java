package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.Context;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Stereotype;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.inject.Inject;
import jakarta.inject.Scope;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionScopeProbe extends HttpServlet {
    @Scope @Retention(RetentionPolicy.RUNTIME)
    public @interface TestScope {}

    // A pseudo-scope alone is not a bean-defining annotation in CDI Lite.
    @Stereotype @Retention(RetentionPolicy.RUNTIME)
    public @interface Component {}

    @Component @TestScope
    public static class Item {
        @Inject Child child;
        int destroyed;
        @PreDestroy void close() { destroyed++; }
    }

    @Dependent
    public static class Child {
        int destroyed;
        @PreDestroy void close() { destroyed++; }
    }

    @Dependent
    public static class Consumer {
        @Inject Item item;
    }

    public static class Product {
        int disposed;
    }

    @Dependent
    public static class Factory {
        @Produces @TestScope Product create() { return new Product(); }
        void dispose(@Disposes Product product) { product.disposed++; }
    }

    public static class TestContext implements Context {
        boolean active;
        Contextual<?> key;
        CreationalContext<?> creation;
        Object value;

        @Override public boolean isActive() { return active; }
        @Override public Class<? extends Annotation> getScope() { return TestScope.class; }

        @Override @SuppressWarnings("unchecked")
        public <T> T get(Contextual<T> bean) {
            if (!active) throw new ContextNotActiveException();
            if (key != null && !key.equals(bean)) throw new AssertionError("unexpected key");
            return (T) value;
        }

        @Override public <T> T get(Contextual<T> bean, CreationalContext<T> owner) {
            T current = get(bean);
            if (current != null || owner == null) return current;
            current = bean.create(owner);
            key = bean;
            creation = owner;
            value = current;
            return current;
        }

        @SuppressWarnings("unchecked")
        void destroy() {
            var bean = (Contextual<Object>) key;
            var owner = (CreationalContext<Object>) creation;
            Object instance = value;
            key = null;
            creation = null;
            value = null;
            bean.destroy(instance, owner);
        }
    }

    public static class Registration implements Extension {
        final TestContext first = new TestContext();
        final TestContext second = new TestContext();

        public void register(@Observes AfterBeanDiscovery event) {
            event.addContext(first);
            event.addContext(second);
        }
    }

    @Inject BeanManager manager;
    @Inject Instance<Item> items;
    @Inject Instance<Consumer> consumers;
    @Inject Instance<Product> products;
    int requests;

    @SuppressWarnings("unchecked")
    public String result() {
        var registration = manager.getExtension(Registration.class);
        var first = registration.first;
        var second = registration.second;
        var bean = (Bean<Item>) manager.resolve(manager.getBeans(Item.class));
        if (bean == null || bean.getScope() != TestScope.class)
            throw new AssertionError("scope metadata");
        try {
            items.get();
            throw new AssertionError("inactive lookup");
        } catch (ContextNotActiveException expected) {}

        first.active = true;
        Consumer consumer = consumers.get();
        Item a = consumer.item;
        if (a == null || first.get(bean) != a || items.get() != a)
            throw new AssertionError("direct injection");
        consumers.destroy(consumer);
        if (a.destroyed != 0 || a.child.destroyed != 0)
            throw new AssertionError("premature destruction");
        first.active = false;
        second.active = true;
        var owner = manager.createCreationalContext(bean);
        Item b = (Item) manager.getReference(bean, Item.class, owner);
        owner.release();
        if (b == null || a == b || second.get(bean) != b || items.get() != b || b.destroyed != 0)
            throw new AssertionError("manager lookup");
        second.destroy();
        if (a.destroyed != 0 || b.destroyed != 1 || b.child.destroyed != 1 || a.child.destroyed != 0)
            throw new AssertionError("second destruction");
        second.active = false;
        first.active = true;
        if (items.get() != a) throw new AssertionError("reuse");
        first.destroy();
        if (a.destroyed != 1 || a.child.destroyed != 1) throw new AssertionError("first destruction");
        var productBean = (Bean<Product>) manager.resolve(manager.getBeans(Product.class));
        Product product = products.get();
        if (productBean.getScope() != TestScope.class || first.get(productBean) != product
                || products.get() != product || product.disposed != 0)
            throw new AssertionError("producer scope");
        first.destroy();
        if (product.disposed != 1) throw new AssertionError("producer disposal");
        first.active = false;
        return "extension scope " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
