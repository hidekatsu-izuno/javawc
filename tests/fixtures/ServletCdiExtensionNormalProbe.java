package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.NormalScope;
import jakarta.enterprise.context.spi.Context;
import jakarta.enterprise.context.spi.AlterableContext;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.inject.Inject;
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
public class ServletCdiExtensionNormalProbe extends HttpServlet {
    @NormalScope @Retention(RetentionPolicy.RUNTIME)
    public @interface TestScope {}

    @TestScope
    public static class Item {
        int calls;
        int destroyed;
        public int next() { return ++calls; }
        public long add(long value) { return value + ++calls; }
        @PreDestroy void close() { destroyed++; }
    }

    public static class Product {
        int calls;
        int disposed;
        public int next() { return ++calls; }
    }

    @Dependent
    public static class Factory {
        @Produces @TestScope Product create() { return new Product(); }
        void dispose(@Disposes Product product) { product.disposed++; }
    }

    public static class TestContext implements Context {
        boolean active;
        int creationLookups;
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
            creationLookups++;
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

    public static class MutableContext extends TestContext implements AlterableContext {
        int destructions;

        @Override public void destroy(Contextual<?> bean) {
            destructions++;
            if (get(bean) != null) destroy();
        }
    }

    public static class Registration implements Extension {
        final MutableContext first = new MutableContext();
        final TestContext second = new TestContext();

        public void register(@Observes AfterBeanDiscovery event) {
            event.addContext(first);
            event.addContext(second);
        }
    }

    @Inject BeanManager manager;
    @Inject Instance<Item> items;
    @Inject Item direct;
    @Inject Instance<Product> products;
    int requests;

    @SuppressWarnings("unchecked")
    public String result() {
        var registration = manager.getExtension(Registration.class);
        var first = registration.first;
        var second = registration.second;
        var bean = (Bean<Item>) manager.resolve(manager.getBeans(Item.class));
        if (bean == null || bean.getScope() != TestScope.class || !manager.isNormalScope(TestScope.class))
            throw new AssertionError("scope metadata");

        // Reference acquisition is legal even when neither context is active.
        Item lazy = items.get();
        var owner = manager.createCreationalContext(bean);
        Item reference = (Item) manager.getReference(bean, Item.class, owner);
        owner.release();
        Product product = products.get();
        try {
            direct.next();
            throw new AssertionError("inactive invocation");
        } catch (ContextNotActiveException expected) {}
        try {
            items.destroy(lazy);
            throw new AssertionError("inactive destroy");
        } catch (ContextNotActiveException expected) {}

        first.active = true;
        int lookups = first.creationLookups;
        int destroyed = first.destructions;
        items.destroy(lazy);
        if (first.destructions != destroyed + 1 || first.creationLookups != lookups)
            throw new AssertionError("destroy before creation");
        if (first.get(bean) != null || direct.next() != 1 || lazy.next() != 2 || reference.next() != 3)
            throw new AssertionError("lazy delegation");
        if (first.creationLookups != lookups + 1) throw new AssertionError("redundant creation lookup");
        Item a = first.get(bean);
        if (a == null || a == direct || a.calls != 3) throw new AssertionError("first target");
        first.active = false;
        second.active = true;
        if (reference.next() != 1 || direct.next() != 2 || lazy.next() != 3)
            throw new AssertionError("context switch");
        Item b = second.get(bean);
        if (a == b || b.calls != 3) throw new AssertionError("second target");
        try {
            items.destroy(lazy);
            throw new AssertionError("non-alterable context");
        } catch (UnsupportedOperationException expected) {}
        if (second.get(bean) != b || b.destroyed != 0) throw new AssertionError("failed destroy");
        second.destroy();
        if (a.destroyed != 0 || b.destroyed != 1) throw new AssertionError("second destruction");
        second.active = false;
        first.active = true;
        if (lazy.next() != 4 || first.get(bean) != a) throw new AssertionError("reuse");
        items.destroy(direct);
        if (a.destroyed != 1) throw new AssertionError("first destruction");
        if (direct.add(4294967296L) != 4294967297L || reference.next() != 2)
            throw new AssertionError("recreated target delegation");
        Item replacement = first.get(bean);
        if (replacement == a || replacement == b || replacement.calls != 2)
            throw new AssertionError("recreated target identity");
        // CDI 4 handle
        try (var handle = items.getHandle()) {
            if (handle.get().next() != 3) throw new AssertionError("handle target");
            handle.destroy();
        }
        // End CDI 4 handle
        if (first.destructions != destroyed + 3) throw new AssertionError("duplicate destruction");
        if (replacement.destroyed != 1 || a.destroyed != 1 || b.destroyed != 1)
            throw new AssertionError("replacement destruction");

        var productBean = (Bean<Product>) manager.resolve(manager.getBeans(Product.class));
        if (productBean.getScope() != TestScope.class || product.next() != 1 || products.get().next() != 2)
            throw new AssertionError("producer scope");
        Product target = first.get(productBean);
        if (target == product || target.calls != 2) throw new AssertionError("producer target");
        products.destroy(product);
        if (target.disposed != 1) throw new AssertionError("producer disposal");
        first.active = false;
        return "extension normal " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
