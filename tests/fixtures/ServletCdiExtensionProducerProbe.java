package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.AnnotatedMethod;
import jakarta.enterprise.inject.spi.AnnotatedParameter;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.Producer;
import jakarta.enterprise.inject.spi.ProcessBean;
import jakarta.enterprise.inject.spi.ProcessBeanAttributes;
import jakarta.enterprise.inject.spi.ProcessInjectionPoint;
import jakarta.enterprise.inject.spi.ProcessProducer;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionProducerProbe extends HttpServlet {
    @Dependent public static class Service {}
    @Dependent public static class Cleanup {
        static int destroyed;
        @PreDestroy void release() { destroyed++; }
    }
    public static class Product {}
    public static class Value {}

    @Dependent public static class Owner {
        static int instances;
        static int productsDisposed;
        static int valuesDisposed;
        static Product lastProduct;
        static Value lastValue;
        Owner() { instances++; }
        @Produces Value field = new Value();
        @Produces Product make(Service service) {
            if (service == null) throw new AssertionError("missing dependency");
            return new Product();
        }

        void disposeProduct(Cleanup cleanup, @Disposes Product product) {
            if (cleanup == null) throw new AssertionError("missing product cleanup");
            lastProduct = product;
            productsDisposed++;
        }

        static void disposeValue(@Disposes Value value, Cleanup cleanup) {
            if (cleanup == null) throw new AssertionError("missing field cleanup");
            lastValue = value;
            valuesDisposed++;
        }
    }

    public static class Registered implements Extension {
        Producer<Product> factory;
        Producer<Value> value;
        boolean owner;
        boolean parameter;
        boolean method;
        boolean field;
        int attributes;
        int beans;
        int requests;

        void ownerAttributes(@Observes ProcessBeanAttributes<Owner> event) {
            if (owner) throw new AssertionError("duplicate owner");
            owner = true;
        }

        void parameter(@Observes ProcessInjectionPoint<Owner, Service> event) {
            if (!owner || parameter) throw new AssertionError("parameter discovery");
            parameter = true;
        }

        void methodAttributes(@Observes ProcessBeanAttributes<Product> event) {
            if (!method) throw new AssertionError("method attributes");
            attributes++;
        }

        void fieldAttributes(@Observes ProcessBeanAttributes<Value> event) {
            if (!field) throw new AssertionError("field attributes");
            attributes++;
        }

        void method(@Observes ProcessProducer<Owner, Product> event) {
            if (!parameter || method) throw new AssertionError("method discovery");
            var site = event.getAnnotatedMember();
            if (!(site instanceof AnnotatedMethod<?>) || !site.isAnnotationPresent(Produces.class)
                    || !site.getJavaMember().getName().equals("make") || site.getBaseType() != Product.class)
                throw new AssertionError("method");
            var points = event.getProducer().getInjectionPoints();
            if (points.size() != 1) throw new AssertionError("method points");
            var point = points.iterator().next();
            if (point.getType() != Service.class || !point.getMember().getName().equals("make")
                    || !(point.getAnnotated() instanceof AnnotatedParameter<?> parameter)
                    || parameter.getPosition() != 0) throw new AssertionError("parameter");
            factory = event.getProducer();
            method = true;
        }

        void field(@Observes ProcessProducer<Owner, Value> event) {
            if (!owner || field) throw new AssertionError("field discovery");
            var site = event.getAnnotatedMember();
            if (!(site instanceof AnnotatedField<?>) || !site.isAnnotationPresent(Produces.class)
                    || !site.getJavaMember().getName().equals("field") || site.getBaseType() != Value.class
                    || !event.getProducer().getInjectionPoints().isEmpty())
                throw new AssertionError("field");
            value = event.getProducer();
            field = true;
        }

        void reversed(@Observes ProcessProducer<Product, Owner> event) {
            throw new AssertionError("reversed types");
        }

        void registered(@Observes ProcessBean<Owner> event) {
            if (attributes != 2) throw new AssertionError("registration");
            beans++;
        }

        void finish(@Observes AfterBeanDiscovery event) {
            if (!field || !method || beans != 3 || Owner.instances != 0) throw new AssertionError("discovery");
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        int expected = ext.requests + 1;
        var context = manager.<Product>createCreationalContext(null);
        Product product = ext.factory.produce(context);
        if (product == null) throw new AssertionError("missing product");
        ext.factory.dispose(product);
        if (Owner.lastProduct != product || Owner.productsDisposed != expected
                || Cleanup.destroyed != 2 * expected - 1)
            throw new AssertionError("product disposal");
        context.release();
        var fieldContext = manager.<Value>createCreationalContext(null);
        Value value = ext.value.produce(fieldContext);
        if (value == null) throw new AssertionError("missing field");
        ext.value.dispose(value);
        if (Owner.lastValue != value || Owner.valuesDisposed != expected
                || Cleanup.destroyed != 2 * expected)
            throw new AssertionError("field disposal");
        fieldContext.release();
        if (Owner.productsDisposed != expected || Owner.valuesDisposed != expected
                || Cleanup.destroyed != 2 * expected)
            throw new AssertionError("repeated disposal");
        return "extension producer " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
