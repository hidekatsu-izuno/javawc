package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.PassivationCapable;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.Serializable;

@Dependent
@WebServlet("/")
public class ServletCdiManagerPassivationProbe extends HttpServlet {
    private static int created;
    private static String previous;

    @ApplicationScoped public static class Service {
        private final int number = ++created;
        public int number() { return number; }
    }

    @Dependent public static class Saved implements Serializable {}

    public static class Product {
        final int number;
        Product(int number) { this.number = number; }
    }

    @Dependent public static class Factory {
        @Produces @Named("first") Product first() { return new Product(1); }
        @Produces @Named("second") Product second = new Product(2);
    }

    @Inject BeanManager manager;
    @Inject Service service;

    private static String id(Bean<?> bean) {
        if (!(bean instanceof PassivationCapable capable)) throw new AssertionError("missing ID");
        String id = capable.getId();
        if (id == null || id.isEmpty() || !id.equals(capable.getId()))
            throw new AssertionError("unstable ID");
        return id;
    }

    private Bean<?> lookup(Bean<?> bean) {
        String key = id(bean);
        var found = manager.getPassivationCapableBean(key);
        if (found != bean || !id(found).equals(key) || found.getBeanClass() != bean.getBeanClass()
                || found.getScope() != bean.getScope())
            throw new AssertionError("lookup metadata");
        return found;
    }

    private String producer(String name, int expected) {
        var bean = lookup(manager.resolve(manager.getBeans(name)));
        if (bean.getBeanClass() != Factory.class || !name.equals(bean.getName()))
            throw new AssertionError("producer metadata");
        var owner = manager.createCreationalContext(bean);
        var value = (Product) manager.getReference(bean, Product.class, owner);
        if (value.number != expected) throw new AssertionError("wrong producer");
        owner.release();
        return id(bean);
    }

    public String result() {
        if (manager.getPassivationCapableBean("missing") != null
                || manager.getPassivationCapableBean("") != null)
            throw new AssertionError("unknown ID");
        try {
            manager.getPassivationCapableBean(null);
            throw new AssertionError("null ID");
        } catch (NullPointerException expected) {}

        var bean = lookup(manager.resolve(manager.getBeans(Service.class)));
        String key = id(bean);
        if (previous != null && !previous.equals(key)) throw new AssertionError("ID changed");
        previous = key;
        var handle = manager.createInstance().select(Service.class).getHandle();
        if (!key.equals(id(handle.getBean()))) throw new AssertionError("handle ID");
        var saved = lookup(manager.resolve(manager.getBeans(Saved.class)));
        if (key.equals(id(saved)) || saved.getScope() != Dependent.class)
            throw new AssertionError("serializable bean");
        if (producer("first", 1).equals(producer("second", 2)))
            throw new AssertionError("producer ID collision");

        var owner = manager.createCreationalContext(bean);
        var reference = (Service) manager.getReference(bean, Service.class, owner);
        int value = reference.number();
        var context = manager.getContext(ApplicationScoped.class);
        if (value != service.number() || value != ((Service) context.get(bean)).number() || created != 1)
            throw new AssertionError("application scope");
        owner.release();
        return "stable managed serializable producers scoped";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
