package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.context.spi.AlterableContext;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Scope;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiManagerContextProbe extends HttpServlet {
    private static int created, destroyed, released, requests;

    @Scope @Retention(RetentionPolicy.RUNTIME)
    public @interface Unregistered {}

    @ApplicationScoped public static class Service {
        private int id = ++created;
        public int id() { return id; }
        @PreDestroy void close() { ++destroyed; }
    }

    @Dependent public static class Item {
        @PreDestroy void close() { ++released; }
    }

    @RequestScoped public static class Visit {
        private int id = ++requests;
        public int id() { return id; }
    }

    public static class Product {}

    @ApplicationScoped public static class Factory {
        @Produces @ApplicationScoped Product make() { return new Product(); }
        void close(@Disposes Product product) { disposed = product; }
    }

    private static Product disposed;
    @Inject BeanManager manager;
    @Inject Service service;
    @Inject Visit visit;

    @SuppressWarnings("unchecked")
    public String result() {
        var app = manager.getContext(ApplicationScoped.class);
        if (!app.isActive() || app.getScope() != ApplicationScoped.class
                || !manager.getContexts(ApplicationScoped.class).contains(app))
            throw new AssertionError("application context");
        var bean = (Bean<Service>) manager.resolve(manager.getBeans(Service.class));
        if (app.get(bean) != null) throw new AssertionError("premature creation");
        var first = app.get(bean, manager.createCreationalContext(bean));
        if (first == null || app.get(bean) != first || service.id() != first.id())
            throw new AssertionError("application instance");
        var alterable = (AlterableContext) app;
        int before = destroyed;
        alterable.destroy(bean);
        alterable.destroy(bean);
        if (destroyed != before + 1 || app.get(bean) != null)
            throw new AssertionError("application destruction");
        int next = service.id();
        if (next == first.id() || app.get(bean).id() != next)
            throw new AssertionError("proxy recreation");
        alterable.destroy(bean);

        var product = (Bean<Product>) manager.resolve(manager.getBeans(Product.class));
        if (app.get(product) != null) throw new AssertionError("premature production");
        var value = app.get(product, manager.createCreationalContext(product));
        if (value == null || app.get(product) != value) throw new AssertionError("producer lookup");
        alterable.destroy(product);
        if (disposed != value || app.get(product) != null) throw new AssertionError("disposer");

        var dependent = manager.getContext(Dependent.class);
        var item = (Bean<Item>) manager.resolve(manager.getBeans(Item.class));
        var owner = manager.createCreationalContext(item);
        var one = dependent.get(item, owner);
        var two = dependent.get(item, owner);
        if (one == null || two == null || one == two || dependent.get(item) != null)
            throw new AssertionError("dependent instances");
        // Weld does not register direct Dependent context lookups for destruction on release.
        owner.release();

        var request = manager.getContext(RequestScoped.class);
        var visitBean = (Bean<Visit>) manager.resolve(manager.getBeans(Visit.class));
        if (!request.isActive() || request.getScope() != RequestScoped.class
                || request.get(visitBean) != null)
            throw new AssertionError("fresh request context");
        int current = visit.id();
        if (request.get(visitBean).id() != current)
            throw new AssertionError("request instance");

        try {
            manager.getContext(Unregistered.class);
            throw new AssertionError("unregistered scope accepted");
        } catch (ContextNotActiveException expected) {
            if (!manager.getContexts(Unregistered.class).isEmpty())
                throw new AssertionError("unregistered contexts");
        }
        return first.id() + "/" + next + "/" + destroyed + "/" + released + "/" + current;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
