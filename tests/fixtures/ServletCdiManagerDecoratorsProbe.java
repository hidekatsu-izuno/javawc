package probe;

import jakarta.annotation.Priority;
import jakarta.decorator.Delegate;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Decorator;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Type;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiManagerDecoratorsProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Flavor { String value(); }

    @Flavor("mint") public static class Mint {}
    @Flavor("apple") public static class Apple {}
    public interface Message { String text(); }
    private static int created;

    @jakarta.decorator.Decorator @Priority(90)
    public static class Inner implements Message {
        @Inject @Delegate Message next;
        public Inner() { ++created; }
        public String text() { return next.text(); }
    }

    @jakarta.decorator.Decorator @Priority(12)
    public static class Outer implements Message {
        private final Message next;
        @Inject public Outer(@Delegate Message next) { ++created; this.next = next; }
        public String text() { return next.text(); }
    }

    @jakarta.decorator.Decorator @Priority(55)
    public static class Flavored implements Message {
        @Inject @Delegate @Flavor("mint") Message next;
        public Flavored() { ++created; }
        public String text() { return next.text(); }
    }

    @jakarta.decorator.Decorator @Priority(20)
    public static class Universal implements Message {
        @Inject @Delegate @Any Message next;
        public Universal() { ++created; }
        public String text() { return next.text(); }
    }

    @jakarta.decorator.Decorator
    public static class Xml implements Message {
        @Inject @Delegate Message next;
        public String text() { return next.text(); }
    }

    @jakarta.decorator.Decorator
    public static class Disabled implements Message {
        @Inject @Delegate Message next;
        public String text() { return next.text(); }
    }

    @Inject BeanManager manager;

    private static void check(Decorator<?> decorator, Class<?> expected,
                              Class<? extends Annotation> qualifier) {
        var qualifiers = decorator.getDelegateQualifiers();
        var types = decorator.getDecoratedTypes();
        if (decorator.getBeanClass() != expected || decorator.getScope() != Dependent.class
                || decorator.getDelegateType() != Message.class
                || types.size() != 1 || !types.contains(Message.class)
                || qualifiers.size() != 1 || qualifiers.iterator().next().annotationType() != qualifier)
            throw new AssertionError("decorator metadata");
        var points = decorator.getInjectionPoints();
        if (points.size() != 1 || !points.iterator().next().isDelegate()
                || points.iterator().next().getBean() != decorator
                || !decorator.getTypes().contains(expected) || !decorator.getTypes().contains(Message.class))
            throw new AssertionError("decorator bean");
        if (qualifier == Flavor.class && !((Flavor) qualifiers.iterator().next()).value().equals("mint"))
            throw new AssertionError("delegate qualifier member");
    }

    public String result() {
        Set<Type> types = Set.of(Message.class);
        var mint = Mint.class.getAnnotation(Flavor.class);
        var apple = Apple.class.getAnnotation(Flavor.class);
        var plain = manager.resolveDecorators(types);
        if (plain.size() != 3) throw new AssertionError("default decorators");
        check(plain.get(0), Outer.class, Default.class);
        check(plain.get(1), Inner.class, Default.class);
        check(plain.get(2), Xml.class, Default.class);

        var flavored = manager.resolveDecorators(types, mint);
        if (flavored.size() != 1 || !manager.resolveDecorators(types, apple).isEmpty()
                || !manager.resolveDecorators(Set.of(String.class)).isEmpty())
            throw new AssertionError("qualified decorators");
        check(flavored.get(0), Flavored.class, Flavor.class);
        var any = manager.resolveDecorators(types, Any.Literal.INSTANCE);
        if (any.size() != 1) throw new AssertionError("explicit Any");
        check(any.get(0), Universal.class, Any.class);

        try {
            manager.resolveDecorators(Set.of());
            throw new AssertionError("empty types");
        } catch (IllegalArgumentException expected) {}
        try {
            manager.resolveDecorators(null);
            throw new AssertionError("null types");
        } catch (NullPointerException expected) {}
        try {
            manager.resolveDecorators(types, Outer.class.getAnnotation(Priority.class));
            throw new AssertionError("non-qualifier");
        } catch (IllegalArgumentException expected) {}
        try {
            manager.resolveDecorators(types, mint, mint);
            throw new AssertionError("duplicate qualifier");
        } catch (IllegalArgumentException expected) {}
        if (created != 0) throw new AssertionError("eager construction");
        return "ordered qualified lazy validated";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
