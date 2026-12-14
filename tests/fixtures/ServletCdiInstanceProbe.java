package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.*;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.enterprise.util.AnnotationLiteral;
import jakarta.enterprise.util.TypeLiteral;
import jakarta.enterprise.util.Nonbinding;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiInstanceProbe extends HttpServlet {
    public interface Service { int value(); }
    public interface Missing {}
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Zone { int value(); @Nonbinding String note() default ""; }
    static class Local extends AnnotationLiteral<Zone> implements Zone {
        public int value() { return 3; }
        public String note() { return "ignored"; }
    }
    @Dependent @Zone(3) public static class Third implements Service {
        public int value() { return 3; }
    }
    @Inject @Any Instance<Service> all;
    static int calls, destroyed;
    @Dependent public static class First implements Service {
        public First() { calls++; }
        @jakarta.annotation.PreDestroy void dispose() { destroyed++; }
        public int value() { return 1; }
    }
    @Dependent public static class Second implements Service {
        public Second() { calls++; }
        public int value() { return 2; }
    }
    @Inject Instance<Service> services;
    @Inject Instance<Missing> empty;
    @Inject Instance<First> single;

    private void checkLifecycle() {
        int before = destroyed;
        First head = single.get(), middle = single.get(), tail = single.get();
        single.destroy(middle);
        single.destroy(tail);
        single.destroy(head);
        single.destroy(single.get());
        if (destroyed != before + 4) throw new AssertionError("destroy");
        if (services.stream().count() != 2) throw new AssertionError("stream");
        // BEGIN CDI 4
        int start = calls;
        try { empty.getHandle(); throw new AssertionError("unsatisfied"); }
        catch (UnsatisfiedResolutionException expected) {}
        try { services.getHandle(); throw new AssertionError("ambiguous"); }
        catch (AmbiguousResolutionException expected) {}
        int size = 0;
        for (Instance.Handle<Service> item : services.handles()) {
            if (item.getBean().getScope() != Dependent.class) throw new AssertionError("scope");
            item.close();
            size++;
        }
        if (size != 2 || services.handlesStream().count() != 2 || calls != start)
            throw new AssertionError("lazy");
        Instance.Handle<First> handle = single.getHandle();
        if (handle.getBean().getBeanClass() != First.class) throw new AssertionError("type");
        if (handle.get() != handle.get() || calls != start + 1) throw new AssertionError("reuse");
        handle.destroy();
        handle.close();
        if (destroyed != before + 5) throw new AssertionError("double close");
        try { handle.get(); throw new AssertionError("closed"); }
        catch (IllegalStateException expected) {}
        // END CDI 4
    }

    public String result() {
        checkLifecycle();
        int start = calls;
        if (!empty.isUnsatisfied() || !services.isAmbiguous() || !single.isResolvable())
            throw new AssertionError();
        try { empty.get(); throw new AssertionError(); }
        catch (UnsatisfiedResolutionException expected) {}
        try { services.get(); throw new AssertionError(); }
        catch (AmbiguousResolutionException expected) {}
        Instance<Second> narrowed = services.select(Second.class);
        if (!narrowed.isResolvable() || calls != start) throw new AssertionError();
        int qualified = all.select(new Local()).get().value();
        int typed = all.select(new TypeLiteral<First>() {}).get().value();
        int total = qualified + typed;
        for (Service s : services) total += s.value();
        return total + "/" + narrowed.get().value() + "/" + (single.get() != single.get())
            + "/" + (calls - start);
    }

    protected void doGet(HttpServletRequest req, HttpServletResponse resp) throws IOException {
        resp.getWriter().println(result());
    }
}
