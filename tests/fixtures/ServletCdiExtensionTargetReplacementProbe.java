package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.AlterableContext;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.inject.spi.InjectionTarget;
import jakarta.enterprise.inject.spi.ProcessInjectionTarget;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionTargetReplacementProbe extends HttpServlet {
    @Dependent public static class Service {
        int destroyed;
        @PreDestroy void close() { destroyed++; }
    }

    @Dependent public static class Owner {
        @Inject private Service service;
        CreationalContext<Owner> context;
        int stage;
        @PostConstruct void ready() {
            if (stage != 2 || service == null) throw new AssertionError("initialization");
            stage = 3;
        }
        @PreDestroy void close() {
            if (stage != 4 || service.destroyed != 0) throw new AssertionError("destruction");
            stage = 5;
        }
    }

    public static class Wrapper implements InjectionTarget<Owner> {
        final InjectionTarget<Owner> original;
        int creations;
        int disposals;
        Owner disposed;
        Wrapper(InjectionTarget<Owner> original) { this.original = original; }

        @Override public Set<InjectionPoint> getInjectionPoints() { return original.getInjectionPoints(); }
        @Override public Owner produce(CreationalContext<Owner> context) {
            Owner instance = original.produce(context);
            if (context == null || instance.service != null || instance.stage != 0)
                throw new AssertionError("production");
            instance.context = context;
            instance.stage = 1;
            creations++;
            return instance;
        }
        @Override public void inject(Owner instance, CreationalContext<Owner> context) {
            if (instance.context != context || instance.stage != 1) throw new AssertionError("context");
            original.inject(instance, context);
            if (instance.service == null) throw new AssertionError("field injection");
            instance.stage = 2;
        }
        @Override public void postConstruct(Owner instance) {
            original.postConstruct(instance);
            if (instance.stage != 3) throw new AssertionError("postConstruct");
            instance.stage = 4;
        }
        @Override public void preDestroy(Owner instance) {
            original.preDestroy(instance);
            if (instance.stage != 5) throw new AssertionError("preDestroy");
            instance.stage = 6;
        }
        @Override public void dispose(Owner instance) {
            if (instance.stage != 6 || instance.service.destroyed != 0)
                throw new AssertionError("disposal");
            original.dispose(instance);
            instance.stage = 7;
            disposed = instance;
            disposals++;
        }
    }

    @ApplicationScoped public static class Shared {
        int stage;
        @PostConstruct void unexpected() { throw new AssertionError("original initialization"); }
        @PreDestroy void close() { throw new AssertionError("original destruction"); }
    }

    public static class Independent implements InjectionTarget<Shared> {
        int disposals;
        public Set<InjectionPoint> getInjectionPoints() { return java.util.Collections.emptySet(); }
        public Shared produce(CreationalContext<Shared> context) { return new Shared(); }
        public void inject(Shared instance, CreationalContext<Shared> context) { instance.stage = 1; }
        public void postConstruct(Shared instance) { instance.stage++; }
        public void preDestroy(Shared instance) { instance.stage++; }
        public void dispose(Shared instance) {
            if (instance.stage != 3) throw new AssertionError("shared lifecycle");
            instance.stage++;
            disposals++;
        }
    }

    public static class Registered implements Extension {
        Independent independent = new Independent();
        void shared(@Observes ProcessInjectionTarget<Shared> event) {
            event.setInjectionTarget(independent);
        }

        Wrapper wrapper;
        int requests;

        void target(@Observes ProcessInjectionTarget<Owner> event) {
            wrapper = new Wrapper(event.getInjectionTarget());
            event.setInjectionTarget(wrapper);
            if (event.getInjectionTarget() != wrapper || wrapper.getInjectionPoints().size() != 1)
                throw new AssertionError("replacement");
        }
    }

    @Inject BeanManager manager;
    @Inject Owner injected;

    @SuppressWarnings("unchecked")
    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        int expected = ++ext.requests;
        if (injected.stage != 4 || injected.service.destroyed != 0)
            throw new AssertionError("servlet injection");
        var bean = manager.resolve(manager.getBeans(Owner.class));
        var context = manager.createCreationalContext(bean);
        var instance = (Owner) manager.getReference(bean, Owner.class, context);
        if (instance == injected || instance.service == injected.service || instance.stage != 4
                || ext.wrapper.creations != expected + 1 || ext.wrapper.disposals != expected - 1)
            throw new AssertionError("lookup");
        context.release();
        if (ext.wrapper.disposed != instance || ext.wrapper.disposals != expected || instance.stage != 7
                || instance.service.destroyed != 1 || injected.service.destroyed != 0 || injected.stage != 4)
            throw new AssertionError("release");
        var app = (AlterableContext) manager.getContext(ApplicationScoped.class);
        var shared = (Bean<Shared>) manager.resolve(manager.getBeans(Shared.class));
        Shared current = app.get(shared, manager.createCreationalContext(shared));
        if (current.stage != 2 || app.get(shared) != current)
            throw new AssertionError("shared creation");
        app.destroy(shared);
        app.destroy(shared);
        if (current.stage != 4 || app.get(shared) != null || ext.independent.disposals != expected)
            throw new AssertionError("shared destruction");
        return "extension target replacement " + expected;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
