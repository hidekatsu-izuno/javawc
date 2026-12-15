package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.inject.spi.InjectionTarget;
import jakarta.enterprise.inject.spi.ProcessBean;
import jakarta.enterprise.inject.spi.ProcessInjectionPoint;
import jakarta.enterprise.inject.spi.ProcessInjectionTarget;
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
public class ServletCdiExtensionOverridePointsProbe extends HttpServlet {
    @Dependent public static class Service {}
    public static class Product {}

    @Dependent public static class Owner {
        @Inject Service field;
        @Produces Product make(Service service) { throw new AssertionError("original producer"); }
    }

    public static class Target implements InjectionTarget<Owner> {
        public Set<InjectionPoint> getInjectionPoints() { return Collections.emptySet(); }
        public Owner produce(CreationalContext<Owner> context) { return new Owner(); }
        public void inject(Owner value, CreationalContext<Owner> context) {}
        public void postConstruct(Owner value) {}
        public void preDestroy(Owner value) {}
        public void dispose(Owner value) {}
    }

    public static class Replacement implements Producer<Product> {
        public Set<InjectionPoint> getInjectionPoints() { return Collections.emptySet(); }
        public Product produce(CreationalContext<Product> context) { return new Product(); }
        public void dispose(Product value) {}
    }

    public static class Registered implements Extension {
        Bean<?> owner;
        Bean<?> product;
        int registrations;
        int requests;

        void point(@Observes ProcessInjectionPoint<Owner, Service> event) {
            InjectionPoint point = event.getInjectionPoint();
            if (point.getMember().getName().equals("field") && owner == null) owner = point.getBean();
            else if (point.getMember().getName().equals("make") && product == null) product = point.getBean();
            else throw new AssertionError("unexpected injection point");
        }

        void target(@Observes ProcessInjectionTarget<Owner> event) {
            if (event.getInjectionTarget().getInjectionPoints().size() != 1 || owner.getInjectionPoints().size() != 1)
                throw new AssertionError("original target");
            event.setInjectionTarget(new Target());
            if (!owner.getInjectionPoints().isEmpty()) throw new AssertionError("target update");
        }

        void producer(@Observes ProcessProducer<Owner, Product> event) {
            if (event.getProducer().getInjectionPoints().size() != 1 || product.getInjectionPoints().size() != 1)
                throw new AssertionError("original producer");
            event.setProducer(new Replacement());
            if (!product.getInjectionPoints().isEmpty()) throw new AssertionError("producer update");
        }

        void bean(@Observes ProcessBean<Owner> event) {
            Bean<?> current = event.getBean();
            if ((current != owner && current != product) || !current.getInjectionPoints().isEmpty())
                throw new AssertionError("registered points");
            registrations++;
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        var owner = manager.resolve(manager.getBeans(Owner.class));
        var product = manager.resolve(manager.getBeans(Product.class));
        if (ext.registrations != 2 || ext.owner != owner || ext.product != product
                || !owner.getInjectionPoints().isEmpty() || !product.getInjectionPoints().isEmpty())
            throw new AssertionError("manager points");
        // CDI 4 handles provide independent views of the linked declarations.
        var instances = manager.createInstance();
        if (!instances.select(Owner.class).getHandle().getBean().getInjectionPoints().isEmpty()
                || !instances.select(Product.class).getHandle().getBean().getInjectionPoints().isEmpty())
            throw new AssertionError("handle points");
        return "extension override points " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
