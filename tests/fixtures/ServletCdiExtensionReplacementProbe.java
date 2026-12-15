package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.inject.spi.ProcessProducer;
import jakarta.enterprise.inject.spi.Producer;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.Collections;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionReplacementProbe extends HttpServlet {
    @Dependent public static class Service {
        static int destroyed;
        @PreDestroy void release() { destroyed++; }
    }
    public static class Product {
        boolean wrapped;
    }
    public static class Value {}
    public static class Extra {}

    @Dependent public static class Owner {
        static Product disposed;
        static int disposals;
        @Produces Value field;
        @Produces Extra extra() { throw new AssertionError("unexpected original production"); }
        @Produces Product make(Service service) {
            if (service == null) throw new AssertionError("missing dependency");
            return new Product();
        }

        void discard(@Disposes Product product) {
            disposed = product;
            disposals++;
        }

        void discardField(@Disposes Value value) {
            throw new AssertionError("unexpected original field disposal");
        }
    }

    public static class Wrapper implements Producer<Product> {
        final Producer<Product> original;
        int disposals;
        Wrapper(Producer<Product> original) { this.original = original; }
        @Override public Product produce(CreationalContext<Product> context) {
            Product product = original.produce(context);
            product.wrapped = true;
            return product;
        }
        @Override public void dispose(Product product) {
            disposals++;
            original.dispose(product);
        }
        @Override public Set<InjectionPoint> getInjectionPoints() { return original.getInjectionPoints(); }
    }

    public static class Replacement implements Producer<Value> {
        Value disposed;
        int disposals;
        @Override public Value produce(CreationalContext<Value> context) { return new Value(); }
        @Override public void dispose(Value value) {
            disposed = value;
            disposals++;
        }
        @Override public Set<InjectionPoint> getInjectionPoints() { return Collections.emptySet(); }
    }

    public static class ExtraProducer implements Producer<Extra> {
        Extra disposed;
        int disposals;
        @Override public Extra produce(CreationalContext<Extra> context) { return new Extra(); }
        @Override public void dispose(Extra extra) {
            disposed = extra;
            disposals++;
        }
        @Override public Set<InjectionPoint> getInjectionPoints() { return Collections.emptySet(); }
    }

    public static class Registered implements Extension {
        ExtraProducer extra = new ExtraProducer();
        void extra(@Observes ProcessProducer<Owner, Extra> event) {
            event.setProducer(extra);
        }

        Wrapper wrapper;
        Replacement replacement;
        int requests;

        void method(@Observes ProcessProducer<Owner, Product> event) {
            wrapper = new Wrapper(event.getProducer());
            event.setProducer(wrapper);
            if (event.getProducer() != wrapper) throw new AssertionError("method replacement");
        }

        void field(@Observes ProcessProducer<Owner, Value> event) {
            replacement = new Replacement();
            event.setProducer(replacement);
            if (event.getProducer() != replacement) throw new AssertionError("field replacement");
        }
    }

    @Inject BeanManager manager;
    @Inject Product injected;
    @Inject Value fieldValue;

    public String result() {
        if (injected == null || !injected.wrapped || fieldValue == null)
            throw new AssertionError("servlet injection");
        Registered ext = manager.getExtension(Registered.class);
        int expected = ++ext.requests;
        var bean = manager.resolve(manager.getBeans(Product.class));
        var context = manager.createCreationalContext(bean);
        var product = (Product) manager.getReference(bean, Product.class, context);
        if (!product.wrapped || Service.destroyed != expected - 1 || Owner.disposals != expected - 1)
            throw new AssertionError("wrapped product");
        context.release();
        if (Owner.disposed != product || Owner.disposals != expected || ext.wrapper.disposals != expected
                || Service.destroyed != expected)
            throw new AssertionError("method release");
        var field = manager.resolve(manager.getBeans(Value.class));
        var fieldContext = manager.createCreationalContext(field);
        var value = (Value) manager.getReference(field, Value.class, fieldContext);
        if (value == null || ext.replacement.disposals != expected - 1)
            throw new AssertionError("field value");
        fieldContext.release();
        if (ext.replacement.disposed != value || ext.replacement.disposals != expected)
            throw new AssertionError("field release");
        var extraBean = manager.resolve(manager.getBeans(Extra.class));
        var extraContext = manager.createCreationalContext(extraBean);
        var extra = (Extra) manager.getReference(extraBean, Extra.class, extraContext);
        extraContext.release();
        if (extra == null || ext.extra.disposed != extra || ext.extra.disposals != expected)
            throw new AssertionError("replacement-only disposal");
        return "extension replacement " + expected;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
