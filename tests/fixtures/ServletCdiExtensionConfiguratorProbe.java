package probe;

import jakarta.annotation.PreDestroy;
import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.ProcessProducer;
import jakarta.enterprise.inject.spi.Producer;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionConfiguratorProbe extends HttpServlet {
    @Dependent public static class Service {
        static int destroyed;
        @PreDestroy void release() { destroyed++; }
    }
    public static class Product {
        boolean wrapped;
    }
    public static class Value {}

    @Dependent public static class Owner {
        static Product disposed;
        static int disposals;
        @Produces Value field;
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

    public static class Registered implements Extension {
        Producer<Product> initial;
        int methods;
        int fields;
        int requests;
        int methodDisposals;
        int fieldDisposals;
        Value disposed;

        void first(@Observes @Priority(10) ProcessProducer<Owner, Product> event) {
            initial = event.getProducer();
            try {
                event.setProducer(null);
                throw new AssertionError("null producer");
            } catch (IllegalArgumentException expected) {}
            var config = event.configureProducer();
            try {
                config.produceWith(null);
                throw new AssertionError("null production");
            } catch (IllegalArgumentException expected) {}
            try {
                config.disposeWith(null);
                throw new AssertionError("null disposal");
            } catch (IllegalArgumentException expected) {}
            if (config != event.configureProducer() || initial != event.getProducer())
                throw new AssertionError("observer identity");
            if (config.produceWith(context -> {
                methods++;
                Product result = initial.produce(context);
                result.wrapped = true;
                return result;
            }) != config) throw new AssertionError("fluent production");
            try {
                event.setProducer(initial);
                throw new AssertionError("configuration followed by set");
            } catch (IllegalStateException expected) {}
        }

        void second(@Observes @Priority(20) ProcessProducer<Owner, Product> event) {
            var previous = event.getProducer();
            if (previous == initial || previous.getInjectionPoints().size() != 1)
                throw new AssertionError("configured producer");
            event.configureProducer().disposeWith(product -> {
                methodDisposals++;
                previous.dispose(product);
            });
        }

        void beforeField(@Observes @Priority(10) ProcessProducer<Owner, Value> event) {
            event.setProducer(event.getProducer());
            try {
                event.configureProducer();
                throw new AssertionError("set followed by configuration");
            } catch (IllegalStateException expected) {}
        }

        void field(@Observes @Priority(20) ProcessProducer<Owner, Value> event) {
            var config = event.configureProducer();
            var result = config.produceWith(context -> {
                if (context == null) throw new AssertionError("missing context");
                fields++;
                return new Value();
            }).disposeWith(value -> {
                disposed = value;
                fieldDisposals++;
            });
            if (result != config) throw new AssertionError("fluent disposal");
        }
    }

    @Inject BeanManager manager;
    @Inject Product injected;
    @Inject Value fieldValue;

    public String result() {
        if (!injected.wrapped || fieldValue == null) throw new AssertionError("servlet injection");
        Registered ext = manager.getExtension(Registered.class);
        int expected = ++ext.requests;
        var bean = manager.resolve(manager.getBeans(Product.class));
        var context = manager.createCreationalContext(bean);
        var product = (Product) manager.getReference(bean, Product.class, context);
        if (!product.wrapped || product == injected || ext.methods != expected + 1
                || Service.destroyed != expected - 1 || Owner.disposals != expected - 1)
            throw new AssertionError("product creation");
        context.release();
        if (Owner.disposed != product || Owner.disposals != expected || ext.methodDisposals != expected
                || Service.destroyed != expected) throw new AssertionError("product release");
        var field = manager.resolve(manager.getBeans(Value.class));
        var fieldContext = manager.createCreationalContext(field);
        var value = (Value) manager.getReference(field, Value.class, fieldContext);
        if (value == null || value == fieldValue || ext.fields != expected + 1
                || ext.fieldDisposals != expected - 1) throw new AssertionError("field creation");
        fieldContext.release();
        if (ext.disposed != value || ext.fieldDisposals != expected) throw new AssertionError("field release");
        return "extension configurator " + expected;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
