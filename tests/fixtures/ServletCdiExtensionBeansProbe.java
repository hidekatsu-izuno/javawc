package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.AfterTypeDiscovery;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.AnnotatedMethod;
import jakarta.enterprise.inject.spi.AnnotatedType;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.ProcessBean;
import jakarta.enterprise.inject.spi.ProcessManagedBean;
import jakarta.enterprise.inject.spi.ProcessProducerField;
import jakarta.enterprise.inject.spi.ProcessProducerMethod;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionBeansProbe extends HttpServlet {
    @Dependent public static class Base {}
    @Dependent public static class Child extends Base {}
    public static class Product {}
    public static class Value {}

    @Dependent public static class Owner {
        @Produces Value field;
        void discard(Child unused, @Disposes Value value) { throw new AssertionError("unexpected disposal"); }
        @Produces Product make() { throw new AssertionError("unexpected invocation"); }
    }

    public static class Registered implements Extension {
        int stage;
        int managed;
        int owner;
        int requests;
        Bean<?> child;
        Bean<?> product;
        Bean<?> value;

        void begin(@Observes AfterTypeDiscovery event) {
            if (stage != 0) throw new AssertionError("unexpected start");
            stage = 1;
        }

        void base(@Observes ProcessBean<Base> event) {
            if (stage != 1 || event.getBean().getBeanClass() != Base.class
                    || !(event.getAnnotated() instanceof AnnotatedType<?> type)
                    || type.getJavaClass() != Base.class) throw new AssertionError("base");
            managed++;
        }

        void exact(@Observes ProcessManagedBean<Base> event) {
            if (stage != 1 || event.getAnnotatedBeanClass().getJavaClass() != Base.class
                    || event.getBean().getBeanClass() != Base.class) throw new AssertionError("exact");
            managed += 10;
        }

        void subtype(@Observes ProcessManagedBean<Child> event) {
            if (stage != 1 || child != null) throw new AssertionError("child");
            child = event.getBean();
        }

        // Weld dispatches ProcessBean by declaring class, including producers.
        void holder(@Observes ProcessBean<Owner> event) {
            if (stage != 1 || event.getBean().getBeanClass() != Owner.class)
                throw new AssertionError("owner");
            var site = event.getAnnotated();
            if (site instanceof AnnotatedType<?> type && type.getJavaClass() == Owner.class) owner++;
            else if (site instanceof AnnotatedField<?> field && field.getBaseType() == Value.class) owner += 10;
            else if (site instanceof AnnotatedMethod<?> method && method.getBaseType() == Product.class) owner += 100;
            else throw new AssertionError("unexpected site");
        }

        void unexpected(@Observes ProcessBean<Product> event) {
            throw new AssertionError("unexpected product event");
        }

        void method(@Observes ProcessProducerMethod<Product, Owner> event) {
            var site = event.getAnnotatedProducerMethod();
            if (stage != 1 || product != null || !site.getJavaMember().getName().equals("make")
                    || site.getBaseType() != Product.class || !site.isAnnotationPresent(Produces.class)
                    || event.getAnnotatedDisposedParameter() != null)
                throw new AssertionError("producer method");
            product = event.getBean();
        }

        void field(@Observes ProcessProducerField<Value, Owner> event) {
            var site = event.getAnnotatedProducerField();
            if (stage != 1 || value != null || !site.getJavaMember().getName().equals("field")
                    || site.getBaseType() != Value.class || !site.isAnnotationPresent(Produces.class)
                    || event.getAnnotatedDisposedParameter() == null
                    || event.getAnnotatedDisposedParameter().getPosition() != 1
                    || !event.getAnnotatedDisposedParameter().isAnnotationPresent(Disposes.class))
                throw new AssertionError("producer field");
            value = event.getBean();
        }

        void finish(@Observes AfterBeanDiscovery event) {
            if (stage != 1 || managed != 11 || owner != 111 || child == null || product == null || value == null)
                throw new AssertionError("bean discovery " + stage + " " + managed + " " + owner);
            stage = 2;
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        if (ext.stage != 2 || manager.resolve(manager.getBeans(Child.class)) != ext.child
                || manager.resolve(manager.getBeans(Product.class)) != ext.product
                || manager.resolve(manager.getBeans(Value.class)) != ext.value)
            throw new AssertionError("bean identity");
        return "extension beans " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
