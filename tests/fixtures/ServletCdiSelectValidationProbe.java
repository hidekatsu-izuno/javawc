package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.util.Nonbinding;
import jakarta.enterprise.util.TypeLiteral;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Annotation;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiSelectValidationProbe extends HttpServlet {
    @Retention(RetentionPolicy.RUNTIME) public @interface Plain {}
    @Qualifier @Retention(RetentionPolicy.RUNTIME) public @interface Level {
        int value();
        @Nonbinding String note() default "";
    }
    @Qualifier @Retention(RetentionPolicy.RUNTIME) @Repeatable(Tags.class)
    public @interface Tag { int value(); }
    @Retention(RetentionPolicy.RUNTIME) public @interface Tags { Tag[] value(); }

    @Plain @Level(1) @Tag(1) public static class One {}
    @Level(1) public static class Equal {}
    @Level(value = 1, note = "other") public static class DifferentNote {}
    @Level(2) @Tag(2) public static class Two {}
    @Dependent @Tag(1) @Tag(2) public static class Both {}
    public interface Missing {}
    public interface Child extends Missing {}

    @Inject @Any Instance<Missing> empty;
    @Inject @Level(1) Instance<Missing> qualified;
    @Inject @Any Instance<Both> both;
    @Inject @Any Event<Missing> event;
    @Inject BeanManager manager;
    int requests;

    // Validation must run at selection, even when resolution has no candidates.
    void check(Class<?> expected, Annotation... qualifiers) {
        var type = new TypeLiteral<Missing>() {};
        for (int operation = 0; operation < 7; operation++) {
            try {
                switch (operation) {
                    case 0 -> empty.select(qualifiers);
                    case 1 -> empty.select(Missing.class, qualifiers);
                    case 2 -> empty.select(type, qualifiers);
                    case 3 -> manager.getBeans(Missing.class, qualifiers);
                    case 4 -> event.select(qualifiers);
                    case 5 -> event.select(Missing.class, qualifiers);
                    case 6 -> event.select(type, qualifiers);
                }
                if (expected != null) throw new AssertionError("accepted invalid qualifier " + operation);
            } catch (IllegalArgumentException e) {
                if (expected != IllegalArgumentException.class) throw e;
            } catch (NullPointerException e) {
                if (expected != NullPointerException.class) throw e;
            }
        }
    }

    void rejectConflict(Instance<Missing> selection, Level conflict) {
        var type = new TypeLiteral<Child>() {};
        for (int operation = 0; operation < 3; operation++) {
            try {
                switch (operation) {
                    case 0 -> selection.select(conflict);
                    case 1 -> selection.select(Child.class, conflict);
                    case 2 -> selection.select(type, conflict);
                }
                throw new AssertionError("accepted conflicting qualifier " + operation);
            } catch (IllegalArgumentException expected) {}
        }
    }

    public String result() {
        var first = One.class.getAnnotation(Level.class);
        var second = Two.class.getAnnotation(Level.class);
        var a = One.class.getAnnotation(Tag.class);
        var b = Two.class.getAnnotation(Tag.class);
        check(IllegalArgumentException.class, One.class.getAnnotation(Plain.class));
        check(IllegalArgumentException.class, first, first);
        check(IllegalArgumentException.class, first, second);
        check(NullPointerException.class, (Annotation) null);
        check(null, first, a);
        check(null, a, a);
        check(null, a, b);
        if (!both.select(a, b).isResolvable() || manager.getBeans(Both.class, a, b).size() != 1)
            throw new AssertionError("repeatable selection");
        var equal = Equal.class.getAnnotation(Level.class);
        var differentNote = DifferentNote.class.getAnnotation(Level.class);
        Annotation[] supplied = {first};
        var selected = empty.select(supplied);
        supplied[0] = second;
        rejectConflict(selected, second);
        rejectConflict(qualified, second);
        rejectConflict(selected.select(equal).select(a).select(b), second);
        rejectConflict(empty.select(Missing.class, first), second);
        rejectConflict(empty.select(new TypeLiteral<Missing>() {}, first), second);
        if (!qualified.select(equal).isUnsatisfied() || !empty.select(second).isUnsatisfied())
            throw new AssertionError("parent selection changed");
        if (!both.select(a).select(b).select(a).isResolvable())
            throw new AssertionError("chained repeatable selection");
        event.select(first).select(second);
        // Weld compares whole annotations here, including @Nonbinding members.
        rejectConflict(selected, differentNote);
        rejectConflict(qualified, differentNote);
        return "select validation " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
