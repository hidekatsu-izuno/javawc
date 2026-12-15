package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.AmbiguousResolutionException;
import jakarta.enterprise.inject.TransientReference;
import jakarta.enterprise.inject.UnsatisfiedResolutionException;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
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
public class ServletCdiProviderResolutionProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Missing {}

    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Selected {}

    public interface Service {}
    @Dependent public static class First implements Service {}
    @Dependent public static class Second implements Service {}
    @Dependent @Selected public static class Chosen implements Service {
        static int created;
        int destroyed;
        Chosen() { created++; }
        @PreDestroy void close() { destroyed++; }
    }

    @Dependent public static class Owner {
        final Provider<Service> missing;
        @Inject Provider<Service> ambiguous;
        @Inject @Selected Provider<Service> selected;

        Chosen temporary;

        @Inject Owner(@Missing Provider<Service> missing) {
            this.missing = missing;
        }

        @Inject void initialize(@TransientReference @Selected Provider<Service> provider) {
            temporary = (Chosen) provider.get();
            if (temporary.destroyed != 0) throw new AssertionError("premature release");
        }

        void verifyFailures() {
            try {
                missing.get();
                throw new AssertionError("missing dependency resolved");
            } catch (UnsatisfiedResolutionException expected) {}
            try {
                ambiguous.get();
                throw new AssertionError("ambiguous dependency resolved");
            } catch (AmbiguousResolutionException expected) {}
        }
    }

    @Inject BeanManager manager;
    int requests;

    public String result() {
        int before = Chosen.created;
        var bean = manager.resolve(manager.getBeans(Owner.class));
        var left = manager.createCreationalContext(bean);
        var right = manager.createCreationalContext(bean);
        var first = (Owner) manager.getReference(bean, Owner.class, left);
        var second = (Owner) manager.getReference(bean, Owner.class, right);
        if (first.temporary == second.temporary || first.temporary.destroyed != 1
                || second.temporary.destroyed != 1)
            throw new AssertionError("transient provider");
        first.verifyFailures();
        if (Chosen.created != before + 2) throw new AssertionError("eager construction");
        var a = (Chosen) first.selected.get();
        var b = (Chosen) second.selected.get();
        first.verifyFailures();
        var c = (Chosen) first.selected.get();
        if (a == b || a == c || b == c || Chosen.created != before + 5
                || a.destroyed != 0 || b.destroyed != 0 || c.destroyed != 0)
            throw new AssertionError("dependent construction");
        left.release();
        if (a.destroyed != 1 || b.destroyed != 0 || c.destroyed != 1)
            throw new AssertionError("left context");
        right.release();
        if (a.destroyed != 1 || b.destroyed != 1 || c.destroyed != 1
                || first.temporary.destroyed != 1 || second.temporary.destroyed != 1)
            throw new AssertionError("right context");
        return "provider resolution " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
