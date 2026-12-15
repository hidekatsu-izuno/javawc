package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiManagerProviderProbe extends HttpServlet {
    public interface Service<T> {}

    @Dependent public static class Resource implements Service<String> {
        static int created;
        int destroyed;
        Resource() { created++; }
        @PreDestroy void close() { destroyed++; }
    }

    @Dependent public static class Other implements Service<Integer> {}

    @Dependent public static class Owner {
        @Inject Provider<Resource> provider;
        @Inject Instance<Resource> instance;
        @Inject Provider<Service<String>> typedProvider;
        @Inject Instance<Service<String>> typedInstance;
    }

    public static class Product {
        final Resource input;
        Product(Resource input) { this.input = input; }
    }
    static int attempts;
    static int disposed, nulls;
    @jakarta.enterprise.inject.Produces
    static Product produce(Resource input) { return ++attempts % 2 == 1 ? null : new Product(input); }
    static void dispose(@jakarta.enterprise.inject.Disposes Product value) {
        if (value == null) nulls++;
        else disposed++;
    }

    @Dependent public static class Factory {
        @Inject Instance<Product> products;
    }

    @SuppressWarnings("unchecked")
    void verifyProduct() {
        var bean = manager.resolve(manager.getBeans(Factory.class));
        var context = manager.createCreationalContext(bean);
        var point = bean.getInjectionPoints().iterator().next();
        var products = (Instance<Product>) manager.getInjectableReference(point, context);
        int released = disposed, empty = nulls;
        if (products.get() != null) throw new AssertionError("nullable product");
        Product value = products.get();
        if (value.input.destroyed != 0) throw new AssertionError("premature parameter cleanup");
        products.destroy(value);
        if (disposed != released + 1 || value.input.destroyed != 1 || nulls != empty)
            throw new AssertionError("product and parameter disposal");
        context.release();
        if (disposed != released + 1 || value.input.destroyed != 1 || nulls != empty + 1)
            throw new AssertionError("context cleanup");
    }

    // BEGIN CDI 4
    void verifyNullableHandle() {
        int before = attempts;
        int released = disposed, empty = nulls;
        var bean = manager.resolve(manager.getBeans(Factory.class));
        var context = manager.createCreationalContext(bean);
        var point = bean.getInjectionPoints().iterator().next();
        var products = (Instance<?>) manager.getInjectableReference(point, context);
        var handle = products.getHandle();
        handle.close();
        if (attempts != before || handle.get() != null || attempts != before + 1)
            throw new AssertionError("unresolved handle");
        handle.destroy();
        if (disposed != released) throw new AssertionError("disposed null");
        var value = handle.get();
        if (value == null || value != handle.get() || attempts != before + 2)
            throw new AssertionError("retry nullable producer");
        handle.close();
        handle.destroy();
        if (disposed != released + 1 || nulls != empty) throw new AssertionError("disposer count");
        context.release();
        if (disposed != released + 1 || nulls != empty + 1) throw new AssertionError("context disposal");
        try {
            handle.get();
            throw new AssertionError("closed handle");
        } catch (IllegalStateException expected) {}
    }
    // END CDI 4

    @Inject BeanManager manager;
    int requests;

    @SuppressWarnings("unchecked")
    public String result() {
        verifyProduct();
        // BEGIN CDI 4
        verifyNullableHandle();
        // END CDI 4
        var bean = manager.resolve(manager.getBeans(Owner.class));
        int checked = 0;
        for (var point : bean.getInjectionPoints()) {
            String name = point.getMember().getName();
            boolean instance = name.equals("instance") || name.equals("typedInstance");
            int before = Resource.created;
            var left = manager.createCreationalContext(bean);
            var right = manager.createCreationalContext(bean);
            var first = (Provider<?>) manager.getInjectableReference(point, left);
            var second = (Provider<?>) manager.getInjectableReference(point, right);
            if (Resource.created != before) throw new AssertionError("eager lookup");
            // BEGIN CDI 4
            Instance.Handle<?> handle = null;
            if (instance) {
                handle = ((Instance<?>) first).getHandle();
                handle.close();
            }
            // END CDI 4
            var a = (Resource) first.get();
            var b = (Resource) second.get();
            var c = (Resource) first.get();
            if (a == b || a == c || b == c || Resource.created != before + 3
                    || a.destroyed != 0 || b.destroyed != 0 || c.destroyed != 0)
                throw new AssertionError("dependent construction");
            if (instance) {
                ((Instance<Resource>) first).destroy(a);
                if (a.destroyed != 1 || b.destroyed != 0 || c.destroyed != 0)
                    throw new AssertionError("explicit destruction");
            }
            // BEGIN CDI 4
            Resource held = instance ? (Resource) handle.get() : null;
            // END CDI 4
            left.release();
            // BEGIN CDI 4
            if (instance) {
                if (held.destroyed != 1) throw new AssertionError("handle release");
                handle.close();
                if (held.destroyed != 1) throw new AssertionError("duplicate handle cleanup");
            }
            // END CDI 4
            if (a.destroyed != 1 || b.destroyed != 0 || c.destroyed != 1)
                throw new AssertionError("left context " + name);
            right.release();
            if (a.destroyed != 1 || b.destroyed != 1 || c.destroyed != 1)
                throw new AssertionError("right context " + name);
            checked++;
        }
        if (checked != 4) throw new AssertionError("missing injection points");
        return "manager provider lifecycle " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
