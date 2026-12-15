package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.AfterTypeDiscovery;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.AnnotatedMethod;
import jakarta.enterprise.inject.spi.AnnotatedType;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.ProcessBean;
import jakarta.enterprise.inject.spi.ProcessBeanAttributes;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionAttributesProbe extends HttpServlet {
    @Dependent @Named("base") public static class Base {}
    @Dependent public static class Child extends Base {}
    public static class Product {}
    public static class Value {}

    @Dependent @Named("owner") public static class Owner {
        @Produces @Named("fieldValue") Value field;
        @Produces @Named("product") Product make() { throw new AssertionError("unexpected invocation"); }
    }

    public static class Registered implements Extension {
        int phase;
        int attributes;
        int beans;
        int requests;

        void begin(@Observes AfterTypeDiscovery event) {
            if (phase != 0) throw new AssertionError("unexpected start");
            phase = 1;
        }

        void check(ProcessBeanAttributes<?> event, Class<?> type, String name, int bit) {
            var attr = event.getBeanAttributes();
            if (phase != 1 || (attributes & bit) != 0 || event.getAnnotated().getBaseType() != type
                    || !name.equals(attr.getName()) || attr.getScope() != Dependent.class
                    || !attr.getTypes().contains(type) || !attr.getTypes().contains(Object.class)
                    || attr.getQualifiers().size() != 3 || attr.isAlternative()
                    || !attr.getStereotypes().isEmpty())
                throw new AssertionError("attributes " + type.getName() + " " + attr.getName());
            attributes |= bit;
        }

        void base(@Observes ProcessBeanAttributes<Base> event) {
            if (!(event.getAnnotated() instanceof AnnotatedType<?>)) throw new AssertionError("base site");
            check(event, Base.class, "base", 1);
        }

        void owner(@Observes ProcessBeanAttributes<Owner> event) {
            if (!(event.getAnnotated() instanceof AnnotatedType<?>)) throw new AssertionError("owner site");
            check(event, Owner.class, "owner", 2);
        }

        void product(@Observes ProcessBeanAttributes<Product> event) {
            if (!(event.getAnnotated() instanceof AnnotatedMethod<?> method)
                    || !method.getJavaMember().getName().equals("make")
                    || !method.isAnnotationPresent(Produces.class)) throw new AssertionError("method site");
            check(event, Product.class, "product", 4);
        }

        void field(@Observes ProcessBeanAttributes<Value> event) {
            if (!(event.getAnnotated() instanceof AnnotatedField<?> field)
                    || !field.getJavaMember().getName().equals("field")
                    || !field.isAnnotationPresent(Produces.class)) throw new AssertionError("field site");
            check(event, Value.class, "fieldValue", 8);
        }

        void registered(@Observes ProcessBean<Owner> event) {
            if (phase != 1 || attributes != 15) throw new AssertionError("registration " + attributes);
            beans++;
        }

        void finish(@Observes AfterBeanDiscovery event) {
            if (phase != 1 || attributes != 15 || beans != 3)
                throw new AssertionError("discovery " + attributes + " " + beans);
            phase = 2;
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        if (ext.phase != 2) throw new AssertionError("incomplete discovery");
        return "extension attributes " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
