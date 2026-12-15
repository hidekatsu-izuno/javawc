package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.ProcessInjectionPoint;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionLatePointProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Missing {}

    public interface Service {}
    @Dependent public static class First implements Service {}
    @Dependent public static class Second implements Service {}

    static void check(Service missing, Service ambiguous) {
        if (!(missing instanceof First) || !(ambiguous instanceof Second))
            throw new AssertionError("wrong injection");
    }

    public static class Product {}

    @Dependent public static class Owner {
        @Inject @Missing Service missing;
        @Inject Service ambiguous;
        boolean initialized;

        @Inject Owner(@Missing Service first, Service second) {
            check(first, second);
        }

        @Inject void init(@Missing Service first, Service second) {
            check(first, second);
            initialized = true;
        }

        @Produces Product product(@Missing Service first, Service second) {
            check(first, second);
            if (!initialized) throw new AssertionError("initializer");
            return new Product();
        }
    }

    @Dependent public static class Unused {
        @Inject @Missing Service missing;
        public Unused() { throw new AssertionError("unexpected construction"); }
    }

    public static class Registered implements Extension {
        int missing;
        int ambiguous;
        int unused;
        int requests;

        void redirect(@Observes ProcessInjectionPoint<Owner, Service> event) {
            if (event.getInjectionPoint().getAnnotated().isAnnotationPresent(Missing.class)) {
                event.configureInjectionPoint().qualifiers(Default.Literal.INSTANCE).type(First.class);
                missing++;
            } else {
                event.configureInjectionPoint().type(Second.class);
                ambiguous++;
            }
        }

        void lazy(@Observes ProcessInjectionPoint<Unused, Service> event) {
            event.configureInjectionPoint().qualifiers(Default.Literal.INSTANCE).type(First.class);
            unused++;
        }
    }

    @Inject BeanManager manager;
    @Inject Owner owner;
    @Inject Product product;

    public String result() {
        var ext = manager.getExtension(Registered.class);
        if (ext.missing != 4 || ext.ambiguous != 4 || ext.unused != 1)
            throw new AssertionError("discovery");
        if (manager.getBeans(Service.class).size() != 2 || !owner.initialized || product == null)
            throw new AssertionError("lookup");
        check(owner.missing, owner.ambiguous);
        return "extension late point " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
