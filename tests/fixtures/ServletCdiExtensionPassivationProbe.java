package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.NormalScope;
import jakarta.enterprise.context.spi.Context;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.IllegalProductException;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.TransientReference;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.Serializable;
import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionPassivationProbe extends HttpServlet {
    @NormalScope(passivating = true) @Retention(RetentionPolicy.RUNTIME)
    public @interface StoredScope {}

    @NormalScope @Retention(RetentionPolicy.RUNTIME)
    public @interface LiveScope {}

    @NormalScope(passivating = true) @Retention(RetentionPolicy.RUNTIME)
    public @interface ProductScope {}

    public static class Product {
        public int id() { return 0; }
    }

    public static class StoredProduct extends Product implements Serializable {
        @Override public int id() { return 1; }
    }

    @Dependent
    public static class Factory {
        static int mode;
        @Produces @ProductScope Product make() {
            if (mode == 0) return new StoredProduct();
            return mode == 1 ? new Product() : null;
        }
    }

    @Dependent
    public static class Temporary {}

    @Dependent
    public static class State implements Serializable {
        int calls;
    }

    @LiveScope
    public static class Service {
        int calls;
        public int next() { return ++calls; }
    }

    @StoredScope
    public static class Item implements Serializable {
        @Inject transient Temporary temporary;
        @Inject State state;
        @Inject Service service;

        protected Item() {}

        @Inject Item(@TransientReference Temporary constructorArg) {
            if (constructorArg == null) throw new AssertionError("constructor argument");
        }

        @Inject void setup(@TransientReference Temporary initializerArg) {
            if (initializerArg == null) throw new AssertionError("initializer argument");
        }

        public int next() {
            if (!(service instanceof Serializable)) throw new AssertionError("nonserializable proxy");
            if (temporary == null || service.next() != ++state.calls)
                throw new AssertionError("injected state");
            return state.calls;
        }
    }

    // This probe registers one bean per scope and checks deployment rules.
    // Neither context writes the instance graph to a stream.
    public static class TestContext implements Context {
        final Class<? extends Annotation> scope;
        Object value;

        TestContext(Class<? extends Annotation> scope) { this.scope = scope; }

        @Override public boolean isActive() { return true; }
        @Override public Class<? extends Annotation> getScope() { return scope; }

        @Override @SuppressWarnings("unchecked")
        public <T> T get(Contextual<T> bean) { return (T) value; }

        @Override public <T> T get(Contextual<T> bean, CreationalContext<T> owner) {
            if (value == null && owner != null) value = bean.create(owner);
            return get(bean);
        }
    }

    public static class Registration implements Extension {
        final TestContext products = new TestContext(ProductScope.class);
        public void register(@Observes AfterBeanDiscovery event) {
            event.addContext(new TestContext(StoredScope.class));
            event.addContext(new TestContext(LiveScope.class));
            event.addContext(products);
        }
    }

    @Inject BeanManager manager;
    @Inject Item item;
    @Inject Product product;

    public String result() {
        if (!manager.isNormalScope(StoredScope.class) || !manager.isPassivatingScope(StoredScope.class)
                || !manager.isNormalScope(LiveScope.class) || manager.isPassivatingScope(LiveScope.class))
            throw new AssertionError("scope flags");
        var products = manager.getExtension(Registration.class).products;
        Factory.mode = 0;
        if (product.id() != 1) throw new AssertionError("serializable product");
        products.value = null;
        for (int mode = 1; mode <= 2; mode++) {
            Factory.mode = mode;
            try {
                product.id();
                throw new AssertionError("invalid product " + mode);
            } catch (IllegalProductException expected) {}
        }
        return "extension passivation " + item.next();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
