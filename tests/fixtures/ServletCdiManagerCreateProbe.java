package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.inject.spi.InjectionTarget;
import jakarta.enterprise.inject.spi.InjectionTargetFactory;
import jakarta.enterprise.inject.spi.Producer;
import jakarta.enterprise.inject.spi.ProducerFactory;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanAttributes;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiManagerCreateProbe extends HttpServlet {
    @Dependent public static class Service {
        boolean closed;
        @PreDestroy void stop() {
            if (closed) throw new AssertionError("double release");
            closed = true;
        }
    }

    // Intentionally lacks a bean-defining annotation.
    @Named("direct") public static class Plain {
        @Inject private Service service;
        int stage;

        @PostConstruct void start() {
            if (stage != 0 || service.closed) throw new AssertionError("start");
            stage = 1;
        }

        @PreDestroy void stop() {
            if (stage != 1 || service.closed) throw new AssertionError("stop");
            stage = 2;
        }
    }

    public static class Product {
        final Owner owner;
        final Service service;
        Product(Owner owner, Service service) {
            this.owner = owner;
            this.service = service;
        }

        @PostConstruct void start() { throw new AssertionError("product start"); }
        @PreDestroy void stop() { throw new AssertionError("product stop"); }
    }

    @Dependent public static class Owner {
        boolean closed;
        @Produces @Named("made") Product make(Service service) { return new Product(this, service); }
        @PreDestroy void stop() { closed = true; }
    }

    @Inject BeanManager manager;

    private static void check(Bean<?> bean, Class<?> declaring, Class<?> type, String name, String member) {
        if (bean.getBeanClass() != declaring || bean.getScope() != Dependent.class
                || !name.equals(bean.getName()) || !bean.getTypes().contains(type)
                || !bean.getTypes().contains(Object.class) || !bean.getStereotypes().isEmpty()
                || bean.isAlternative() || bean.getQualifiers().size() != 3)
            throw new AssertionError(name + " attributes");
        var points = bean.getInjectionPoints();
        if (points.size() != 1) throw new AssertionError(name + " points");
        var point = points.iterator().next();
        if (point.getBean() != bean || point.getType() != Service.class
                || !point.getMember().getName().equals(member))
            throw new AssertionError(name + " point");
    }

    private void classBean() {
        var type = manager.createAnnotatedType(Plain.class);
        var bean = manager.createBean(manager.createBeanAttributes(type), Plain.class,
                manager.getInjectionTargetFactory(type));
        check(bean, Plain.class, Plain.class, "direct", "service");
        var context = manager.createCreationalContext(bean);
        Plain value = bean.create(context);
        if (value.stage != 1 || value.service.closed) throw new AssertionError("create");
        bean.destroy(value, context);
        if (value.stage != 2 || !value.service.closed) throw new AssertionError("destroy");
        if (!manager.getBeans(Plain.class).isEmpty()) throw new AssertionError("registered");
    }

    @SuppressWarnings("unchecked")
    private void producerBean() {
        var owner = (Bean<Owner>) manager.resolve(manager.getBeans(Owner.class));
        for (var method : manager.createAnnotatedType(Owner.class).getMethods()) {
            if (!method.isAnnotationPresent(Produces.class)) continue;
            var attributes = (BeanAttributes<Product>) manager.createBeanAttributes(method);
            var bean = manager.createBean(attributes, Owner.class, manager.getProducerFactory(method, owner));
            check(bean, Owner.class, Product.class, "made", "make");
            var context = manager.createCreationalContext(bean);
            Product value = bean.create(context);
            if (!value.owner.closed || value.service.closed) throw new AssertionError("produce");
            bean.destroy(value, context);
            if (!value.service.closed) throw new AssertionError("dispose");
            return;
        }
        throw new AssertionError("missing producer");
    }

    static class FailingTarget implements InjectionTargetFactory<Plain>, InjectionTarget<Plain> {
        Bean<Plain> created;
        boolean disposed;

        public InjectionTarget<Plain> createInjectionTarget(Bean<Plain> bean) {
            if (bean.getBeanClass() != Plain.class || !"direct".equals(bean.getName()))
                throw new AssertionError("factory metadata");
            created = bean;
            return this;
        }
        public Set<InjectionPoint> getInjectionPoints() { return Set.of(); }
        public Plain produce(CreationalContext<Plain> context) { return new Plain(); }
        public void inject(Plain value, CreationalContext<Plain> context) { value.stage = 1; }
        public void postConstruct(Plain value) {
            if (value.stage != 1) throw new AssertionError("custom inject");
            value.stage = 2;
        }
        public void preDestroy(Plain value) {
            if (value.stage != 2) throw new AssertionError("custom init");
            throw new IllegalStateException("stop failed");
        }
        public void dispose(Plain value) { disposed = true; }
    }

    static class FailingProducer implements ProducerFactory<Plain>, Producer<Plain> {
        Bean<?> created;
        int disposals;

        @SuppressWarnings("unchecked")
        public <T> Producer<T> createProducer(Bean<T> bean) {
            created = bean;
            return (Producer<T>) this;
        }
        public Set<InjectionPoint> getInjectionPoints() { return Set.of(); }
        public Plain produce(CreationalContext<Plain> context) { return new Plain(); }
        public void dispose(Plain value) {
            disposals++;
            throw new IllegalStateException("dispose failed");
        }
    }

    static class TrackingContext implements CreationalContext<Plain> {
        int releases;
        public void push(Plain value) {}
        public void release() { releases++; }
    }

    private void failure() {
        var factory = new FailingTarget();
        var type = manager.createAnnotatedType(Plain.class);
        var bean = manager.createBean(manager.createBeanAttributes(type), Plain.class, factory);
        if (factory.created != bean || !bean.getInjectionPoints().isEmpty())
            throw new AssertionError("custom factory");
        var context = new TrackingContext();
        Plain value = bean.create(context);
        try {
            bean.destroy(value, context);
            throw new AssertionError("missing failure");
        } catch (IllegalStateException expected) {
            if (!"stop failed".equals(expected.getMessage())) throw expected;
        }
        if (factory.disposed || context.releases != 1) throw new AssertionError("cleanup");
    }

    private void disposalFailure() {
        var factory = new FailingProducer();
        var type = manager.createAnnotatedType(Plain.class);
        var bean = manager.createBean(manager.createBeanAttributes(type), Plain.class, factory);
        var context = new TrackingContext();
        Plain value = bean.create(context);
        if (factory.created != bean || value.stage != 0) throw new AssertionError("producer identity");
        try {
            bean.destroy(value, context);
            throw new AssertionError("missing disposal failure");
        } catch (IllegalStateException expected) {
            if (!"dispose failed".equals(expected.getMessage())) throw expected;
        }
        if (factory.disposals != 1 || context.releases != 1) throw new AssertionError("producer cleanup");
    }

    public String result() {
        classBean();
        producerBean();
        failure();
        disposalFailure();
        return "attributes points class producer release";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
