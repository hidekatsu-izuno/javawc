package probe;

import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.NormalScope;
import jakarta.enterprise.context.spi.Context;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Stereotype;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.BeforeBeanDiscovery;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.inject.Inject;
import jakarta.inject.Scope;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiBeforeScopeProbe extends HttpServlet {
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Live {}

    @Retention(RetentionPolicy.RUNTIME)
    public @interface Stored {}

    @Retention(RetentionPolicy.RUNTIME)
    public @interface Direct {}

    @Retention(RetentionPolicy.RUNTIME)
    public @interface Unregistered {}

    // Annotated discovery runs before portable extensions register scopes.
    @Stereotype @Retention(RetentionPolicy.RUNTIME)
    public @interface Component {}

    @Live public static class Undiscovered {}

    @Component @Live
    public static class Item {
        int calls;
        public int next() { return ++calls; }
    }

    public static class LiveContext implements Context {
        boolean active;
        Object target;

        @Override public Class<? extends Annotation> getScope() { return Live.class; }
        @Override public boolean isActive() { return active; }

        @Override @SuppressWarnings("unchecked")
        public <T> T get(Contextual<T> bean) {
            if (!active) throw new ContextNotActiveException();
            return (T) target;
        }

        @Override public <T> T get(Contextual<T> bean, CreationalContext<T> owner) {
            T current = get(bean);
            if (current != null || owner == null) return current;
            current = bean.create(owner);
            target = current;
            return current;
        }
    }

    public static class Registration implements Extension {
        final LiveContext first = new LiveContext();
        final LiveContext second = new LiveContext();

        public void declare(@Observes BeforeBeanDiscovery event) {
            Class<? extends Annotation> scope = Live.class;
            register(event, scope, true);
            register(event, Unregistered.class, false);
            event.addScope(Stored.class, true, true);
            registerDirect(event, Direct.class);
        }

        private void register(BeforeBeanDiscovery event, Class<? extends Annotation> marker, boolean enabled) {
            if (enabled) declareNormal(marker, event, true);
        }

        static void declareNormal(Class<? extends Annotation> marker, BeforeBeanDiscovery event, boolean normal) {
            event.addScope(marker, normal, false);
        }

        private void registerDirect(BeforeBeanDiscovery event, Class<? extends Annotation> marker) {
            event.addScope(marker, false, false);
        }

        public void register(@Observes AfterBeanDiscovery event) {
            event.addContext(first);
            event.addContext(second);
        }
    }

    @Inject BeanManager manager;
    @Inject Item direct;
    @Inject Instance<Item> items;
    int requests;

    void verify(Class<? extends Annotation> scope, boolean normal, boolean passivating) {
        if (!manager.isScope(scope) || manager.isNormalScope(scope) != normal
                || manager.isPassivatingScope(scope) != passivating)
            throw new AssertionError("scope flags " + scope);
        if (scope.isAnnotationPresent(NormalScope.class) || scope.isAnnotationPresent(Scope.class))
            throw new AssertionError("reflection changed " + scope);
    }

    @SuppressWarnings("unchecked")
    public String result() {
        if (!manager.getBeans(Undiscovered.class).isEmpty()) throw new AssertionError("discovery");
        verify(Live.class, true, false);
        verify(Stored.class, true, true);
        verify(Direct.class, false, false);
        if (manager.isScope(Unregistered.class)) throw new AssertionError("unregistered annotation");

        var registration = manager.getExtension(Registration.class);
        var first = registration.first;
        var second = registration.second;
        var bean = (Bean<Item>) manager.resolve(manager.getBeans(Item.class));
        if (bean == null || bean.getScope() != Live.class) throw new AssertionError("scope metadata");
        Item lazy = items.get();
        try {
            direct.next();
            throw new AssertionError("inactive invocation");
        } catch (ContextNotActiveException expected) {}

        first.active = true;
        if (requests == 0 && first.get(bean) != null) throw new AssertionError("early creation");
        if (direct.next() != 3 * requests + 1 || lazy.next() != 3 * requests + 2)
            throw new AssertionError("first target");
        Item a = first.get(bean);
        first.active = false;
        second.active = true;
        if (lazy.next() != requests + 1 || second.get(bean) == a)
            throw new AssertionError("second target");
        second.active = false;
        first.active = true;
        if (lazy.next() != 3 * requests + 3 || first.get(bean) != a)
            throw new AssertionError("reused target");
        first.active = false;
        return "before scope " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        try { res.getWriter().println(result()); }
        catch (AssertionError error) { res.getWriter().println(error.getMessage()); }
    }
}
