package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Alternative;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.util.AnnotationLiteral;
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
public class ServletCdiInstanceAlternativesProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Group {}
    public static class GroupLiteral extends AnnotationLiteral<Group> implements Group {}

    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Plain {}
    public static class PlainLiteral extends AnnotationLiteral<Plain> implements Plain {}

    public interface Service { String id(); }
    @Dependent @Group @Plain public static class Ordinary implements Service {
        private boolean destroyed;
        @jakarta.annotation.PreDestroy void close() { destroyed = true; }
        public String id() { return "O"; }
    }
    @Dependent @Group @Alternative @Priority(10) public static class Lower implements Service {
        public String id() { return "L"; }
    }
    @Dependent @Alternative @Priority(20) public static class Higher implements Service {
        public String id() { return "H"; }
    }
    @Dependent public static class Unrelated {
        public String id() { return "U"; }
    }

    public interface Tied { int bit(); }
    @Dependent public static class Fallback implements Tied {
        public int bit() { throw new AssertionError("ordinary bean must be excluded"); }
    }
    @Dependent @Alternative @Priority(30) public static class First implements Tied {
        public int bit() { return 1; }
    }
    @Dependent @Alternative @Priority(30) public static class Second implements Tied {
        public int bit() { return 2; }
    }

    @Inject @Any Service direct;
    @Inject @Any Instance<Object> beans;
    @Inject @Any Instance<Service> services;

    public String result() {
        var selected = beans.select(Service.class);
        var group = selected.select(new GroupLiteral());
        var plain = group.select(new PlainLiteral());
        var tied = beans.select(Tied.class);
        if (!services.isResolvable() || !selected.isResolvable() || !group.isResolvable()
                || !plain.isResolvable() || !tied.isAmbiguous() || tied.isUnsatisfied())
            throw new AssertionError("alternative resolution");

        if (!(direct instanceof Higher)) throw new AssertionError("direct injection");
        var product = (Ordinary) plain.get();
        beans.destroy(product);
        if (!product.destroyed) throw new AssertionError("parent destruction");
        try {
            tied.get();
            throw new AssertionError("ambiguous lookup succeeded");
        } catch (jakarta.enterprise.inject.AmbiguousResolutionException expected) {
            // Both alternatives have the highest priority.
        }

        int winners = 0, handles = 0;
        for (Service service : services) {
            if (!(service instanceof Higher)) throw new AssertionError("lower priority");
            winners++;
        }
        for (var handle : selected.handles()) {
            if (handle.getBean().getBeanClass() != Higher.class) throw new AssertionError("lower handle");
            handles++;
        }
        int count = 0, tiedHandles = 0, bits = 0, handleBits = 0;
        for (Tied service : tied) {
            bits |= service.bit();
            count++;
        }
        for (var handle : tied.handles()) {
            handleBits |= handle.get().bit();
            tiedHandles++;
        }
        if (bits != 3 || handleBits != 3) throw new AssertionError("missing tied alternative");
        return services.get().id() + "/" + selected.get().id() + "/" + group.get().id()
                + "/" + plain.get().id() + "/" + services.select(Ordinary.class).get().id()
                + "/" + beans.select(new GroupLiteral()).select(Lower.class).get().id()
                + "/" + beans.select(Unrelated.class).get().id() + "/" + winners + "/" + handles
                + "/" + count + "/" + tiedHandles;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
