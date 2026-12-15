package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.AfterTypeDiscovery;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.InjectionTarget;
import jakarta.enterprise.inject.spi.ProcessBean;
import jakarta.enterprise.inject.spi.ProcessBeanAttributes;
import jakarta.enterprise.inject.spi.ProcessInjectionPoint;
import jakarta.enterprise.inject.spi.ProcessInjectionTarget;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionTargetProbe extends HttpServlet {
    @Dependent public static class Service {}
    public interface Contract {}
    @Dependent public static class Owner implements Contract {
        @Inject private Service service;
        static int instances;
        public Owner() { instances++; }
    }

    public static class Registered implements Extension {
        String stages = "";
        Bean<?> owner;
        InjectionTarget<Owner> factory;
        int requests;
        int bounded;
        int empty;

        void begin(@Observes AfterTypeDiscovery event) {
            stages += "start ";
        }

        void point(@Observes ProcessInjectionPoint<Owner, Service> event) {
            owner = event.getInjectionPoint().getBean();
            stages += "point ";
        }

        void target(@Observes ProcessInjectionTarget<Owner> event) {
            var type = event.getAnnotatedType();
            var target = event.getInjectionTarget();
            if (type.getJavaClass() != Owner.class || !type.isAnnotationPresent(Dependent.class)
                    || target.getInjectionPoints().size() != 1 || event.getInjectionTarget() != target)
                throw new AssertionError("target metadata");
            var point = target.getInjectionPoints().iterator().next();
            if (point.getType() != Service.class || !point.getMember().getName().equals("service")
                    || point.getBean() != owner) throw new AssertionError("target point");
            factory = target;
            stages += "target ";
        }

        void bounded(@Observes ProcessInjectionTarget<? extends Contract> event) {
            if (event.getAnnotatedType().getJavaClass() != Owner.class)
                throw new AssertionError("bounded type");
            bounded++;
        }

        void empty(@Observes ProcessInjectionTarget<Service> event) {
            if (!event.getInjectionTarget().getInjectionPoints().isEmpty())
                throw new AssertionError("unexpected injection points");
            empty++;
        }

        void attributes(@Observes ProcessBeanAttributes<Owner> event) {
            stages += "attributes ";
        }

        void bean(@Observes ProcessBean<Owner> event) {
            if (event.getBean() != owner) throw new AssertionError("bean identity");
            stages += "bean ";
        }

        void finish(@Observes AfterBeanDiscovery event) {
            if (Owner.instances != 0) throw new AssertionError("premature instance");
            stages += "end";
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        if (!ext.stages.equals("start point target attributes bean end") || ext.empty != 1 || ext.bounded != 1)
            throw new AssertionError("unexpected notifications " + ext.stages);
        var context = manager.<Owner>createCreationalContext(null);
        Owner instance = ext.factory.produce(context);
        if (instance.service != null) throw new AssertionError("premature injection");
        ext.factory.inject(instance, context);
        ext.factory.postConstruct(instance);
        if (instance.service == null) throw new AssertionError("missing injection");
        ext.factory.preDestroy(instance);
        ext.factory.dispose(instance);
        context.release();
        return "extension target " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
