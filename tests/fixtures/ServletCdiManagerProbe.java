package probe;

import jakarta.annotation.PreDestroy;
import jakarta.annotation.Priority;
import jakarta.enterprise.inject.Alternative;
import jakarta.enterprise.inject.AmbiguousResolutionException;
import jakarta.inject.Named;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanContainer;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiManagerProbe extends HttpServlet {
    private static int created;
    private static String trace = "";

    @Dependent public static class Child {
        final int id = ++created;
        @PreDestroy void close() { trace += "C" + id; }
    }

    @Named("service") @Dependent public static class Service {
        @Inject Child child;
        @PreDestroy void close() { trace += "S" + child.id; }
    }

    public static class Notice { int count; }
    @Dependent public static class Listener {
        void observe(@jakarta.enterprise.event.Observes Notice n,
                     jakarta.enterprise.inject.spi.EventMetadata metadata) {
            var point = metadata.getInjectionPoint();
            if (metadata.getType() != Notice.class || point == null || point.getMember() != null
                    || point.getBean() != null || point.getAnnotated() != null || !point.getQualifiers().isEmpty())
                throw new AssertionError("manager event metadata");
            var type = (java.lang.reflect.ParameterizedType) point.getType();
            if (type.getRawType() != jakarta.enterprise.event.Event.class
                    || type.getActualTypeArguments()[0] != Object.class)
                throw new AssertionError("manager event injection point");
            n.count = metadata.getQualifiers().size();
        }
    }

    public interface Choice {}
    @Dependent public static class Ordinary implements Choice {}
    @Dependent @Alternative @Priority(10) public static class Low implements Choice {}
    @Dependent @Alternative @Priority(20) public static class High implements Choice {}

    public interface Tied {}
    @Dependent @Alternative @Priority(30) public static class First implements Tied {}
    @Dependent @Alternative @Priority(30) public static class Second implements Tied {}

    @Inject BeanManager manager;
    @Inject BeanContainer container;

    @SuppressWarnings("unchecked")
    public String result() {
        var notice = new Notice();
        container.getEvent().fire(notice);
        if (notice.count != 2) throw new AssertionError("manager event qualifiers " + notice.count);
        var services = manager.getBeans(Service.class);
        if (services.size() != 1 || manager.resolve(services).getBeanClass() != Service.class
                || container.resolve(container.getBeans("service")).getBeanClass() != Service.class)
            throw new AssertionError("class or name lookup");
        if (!manager.getBeans("missing").isEmpty() || manager.resolve(manager.getBeans("missing")) != null)
            throw new AssertionError("missing name");
        var choices = manager.getBeans(Choice.class);
        if (choices.size() != 3 || container.resolve(choices).getBeanClass() != High.class)
            throw new AssertionError("alternative precedence " + choices.size());
        try {
            manager.resolve(manager.getBeans(Tied.class));
            throw new AssertionError("ambiguous lookup");
        } catch (AmbiguousResolutionException expected) {
            // Both alternatives have the same priority.
        }
        trace = "";
        Bean<Service> bean = (Bean<Service>) manager.createInstance().select(Service.class).getHandle().getBean();
        var context = container.createCreationalContext(bean);
        var first = (Service) manager.getReference(bean, Service.class, context);
        String result = first.child.id + "/" + trace;
        context.release();
        result += "/" + trace;
        context.release();
        result += "/" + trace;

        var direct = manager.createCreationalContext(bean);
        Service second = bean.create(direct);
        result += "/" + second.child.id + "/" + trace;
        bean.destroy(second, direct);
        result += "/" + trace;
        direct.release();
        result += "/" + trace;

        var invalid = container.createCreationalContext(bean);
        try {
            container.getReference(bean, String.class, invalid);
            throw new AssertionError("invalid bean type accepted");
        } catch (IllegalArgumentException expected) {
            invalid.release();
        }
        return result + "/" + created;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
