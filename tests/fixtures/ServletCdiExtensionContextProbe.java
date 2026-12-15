package probe;

import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.spi.Context;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.BeanManager;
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
public class ServletCdiExtensionContextProbe extends HttpServlet {
    @Scope @Retention(RetentionPolicy.RUNTIME)
    public @interface TestScope {}

    public static class TestContext implements Context {
        boolean active;
        @Override public boolean isActive() { return active; }
        @Override public Class<? extends Annotation> getScope() { return TestScope.class; }
        @Override public <T> T get(Contextual<T> bean) { throw new AssertionError("unexpected lookup"); }
        @Override public <T> T get(Contextual<T> bean, CreationalContext<T> owner) {
            throw new AssertionError("unexpected creation");
        }
    }

    public static class Registration implements Extension {
        final TestContext first = new TestContext();
        final TestContext second = new TestContext();

        public void register(@Observes AfterBeanDiscovery event) {
            event.addContext(first);
            event.addContext(second);
        }
    }

    @Inject BeanManager manager;
    int requests;

    void verifyAll(Registration registration) {
        // CDI 4.1 only
        var contexts = manager.getContexts(TestScope.class);
        var items = contexts.iterator();
        if (contexts.size() != 2 || items.next() != registration.first || items.next() != registration.second)
            throw new AssertionError("context registrations");
        try {
            contexts.clear();
            throw new AssertionError("mutable context list");
        } catch (UnsupportedOperationException expected) {}
        // End CDI 4.1
    }

    public String result() {
        var registration = manager.getExtension(Registration.class);
        verifyAll(registration);
        try {
            manager.getContext(TestScope.class);
            throw new AssertionError("no active context");
        } catch (ContextNotActiveException expected) {}

        registration.first.active = true;
        if (manager.getContext(TestScope.class) != registration.first)
            throw new AssertionError("first context");
        verifyAll(registration);
        registration.second.active = true;
        verifyAll(registration);
        try {
            manager.getContext(TestScope.class);
            throw new AssertionError("two active contexts");
        } catch (IllegalStateException expected) {}

        registration.first.active = false;
        if (manager.getContext(TestScope.class) != registration.second)
            throw new AssertionError("second context");
        registration.second.active = false;
        return "extension contexts " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
