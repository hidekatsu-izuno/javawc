package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

@Dependent
@WebServlet("/")
public class ServletCdiRepeatQualifiersProbe extends HttpServlet {
    @Qualifier
    @Repeatable(Tags.class)
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.FIELD, ElementType.METHOD, ElementType.PARAMETER})
    public @interface Tag {
        String value();
        @Nonbinding String note() default "";
    }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.FIELD, ElementType.METHOD, ElementType.PARAMETER})
    public @interface Tags { Tag[] value(); }

    public interface Service { String value(); }

    @Dependent @Tag("a") @Tag(value = "b", note = "class") @Tag("unique")
    public static class Both implements Service {
        public String value() { return "both"; }
    }

    @Dependent @Tag("a")
    public static class OnlyA implements Service {
        public String value() { return "partial"; }
    }

    @Dependent public static class Fallback implements Service {
        public String value() { return "default"; }
    }

    public static class Product implements Service {
        private final String value;
        public Product(String value) { this.value = value; }
        public String value() { return value; }
    }

    @Dependent public static class Factory {
        @Produces @Tag("b") @Tag("c")
        Service make() { return new Product("method"); }

        @Produces @Tag("a") @Tag("c")
        Service field = new Product("field");
    }

    // Every pair overlaps two other candidates. No individual tag in
    // the pair is sufficient to select the correct bean.
    @Inject @Tag("b") @Tag("a") Service both;
    @Inject @Tag("unique") Service single;
    @Inject @Tag("c") @Tag(value = "b", note = "request") Service method;
    @Inject @Tag("a") @Tag("c") Service field;
    @Inject Service fallback;

    public static class Notice { int calls; }

    @Dependent public static class Listener {
        void both(@Observes @Tag("b") @Tag("a") Notice n) { n.calls += 1; }
        void one(@Observes @Tag("b") Notice n) { n.calls += 2; }
        void unmatched(@Observes @Tag("a") @Tag("c") Notice n) { n.calls += 4; }
    }

    @Inject @Tag("a") @Tag(value = "b", note = "event") Event<Notice> events;

    public String result() {
        Notice n = new Notice();
        events.fire(n);
        if (n.calls != 3) throw new AssertionError("unexpected observer selection " + n.calls);
        return both.value() + "/" + single.value() + "/" + method.value()
                + "/" + field.value() + "/" + fallback.value();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
