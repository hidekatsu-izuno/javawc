package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.AfterTypeDiscovery;
import jakarta.enterprise.inject.spi.AnnotatedConstructor;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.AnnotatedMethod;
import jakarta.enterprise.inject.spi.AnnotatedParameter;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.ProcessBeanAttributes;
import jakarta.enterprise.inject.spi.ProcessInjectionPoint;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionInjectionProbe extends HttpServlet {
    public interface Contract {}
    @Dependent public static class Service implements Contract {}
    public static class Product {}

    @Dependent public static class Owner {
        @Inject private Service field;
        @Inject Owner(Service service) { throw new AssertionError("instantiated"); }
        @Inject void initialize(Service service) {}
        @Produces Product make(Service service) { throw new AssertionError("produced"); }
    }

    public static class Registered implements Extension {
        int stage;
        int points;
        int services;
        int contracts;
        int requests;
        Bean<?> owner;
        Bean<?> product;

        void begin(@Observes AfterTypeDiscovery event) {
            if (stage != 0) throw new AssertionError("unexpected start");
            stage = 1;
        }

        void point(@Observes ProcessInjectionPoint<Owner, Service> event) {
            var point = event.getInjectionPoint();
            var site = point.getAnnotated();
            var member = point.getMember();
            var bean = point.getBean();
            if (point.getType() != Service.class || site.getBaseType() != Service.class
                    || member.getDeclaringClass() != Owner.class || bean.getBeanClass() != Owner.class)
                throw new AssertionError("injection point metadata");
            if (site instanceof AnnotatedField<?> field) {
                if (!member.getName().equals("field") || !field.isAnnotationPresent(Inject.class))
                    throw new AssertionError("field");
                points++;
            } else if (site instanceof AnnotatedParameter<?> parameter && parameter.getPosition() == 0) {
                var callable = parameter.getDeclaringCallable();
                if (callable instanceof AnnotatedConstructor<?>) points += 10;
                else if (callable instanceof AnnotatedMethod<?> && member.getName().equals("initialize"))
                    points += 100;
                else if (callable instanceof AnnotatedMethod<?> && member.getName().equals("make")) {
                    // The event uses the declaring class, but the point belongs to the producer bean.
                    if (stage != 2 || product != null || !callable.isAnnotationPresent(Produces.class))
                        throw new AssertionError("producer");
                    product = bean;
                    return;
                } else throw new AssertionError("callable");
            } else throw new AssertionError("site");
            if (stage != 1 || (owner != null && bean != owner)) throw new AssertionError("managed bean");
            owner = bean;
        }

        void all(@Observes ProcessInjectionPoint<?, Service> event) {
            services++;
        }

        void bounded(@Observes ProcessInjectionPoint<Owner, ? extends Contract> event) {
            contracts++;
        }

        void reversed(@Observes ProcessInjectionPoint<Service, Owner> event) {
            throw new AssertionError("reversed types");
        }

        void unexpected(@Observes ProcessInjectionPoint<Product, Service> event) {
            throw new AssertionError("unexpected product event");
        }

        void managedAttributes(@Observes ProcessBeanAttributes<Owner> event) {
            if (stage != 1 || points != 111 || services != 3) throw new AssertionError("managed attributes");
            stage = 2;
        }

        void producerAttributes(@Observes ProcessBeanAttributes<Product> event) {
            if (stage != 2 || product == null || services != 4) throw new AssertionError("producer attributes");
            stage = 3;
        }

        void finish(@Observes AfterBeanDiscovery event) {
            if (stage != 3 || services != 4 || contracts != 4) throw new AssertionError("discovery");
            stage = 4;
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        if (ext.stage != 4 || manager.resolve(manager.getBeans(Owner.class)) != ext.owner
                || manager.resolve(manager.getBeans(Product.class)) != ext.product)
            throw new AssertionError("bean identity");
        return "extension injection " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
