package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.spi.BeanContainer;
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
import java.lang.annotation.Retention;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.util.Set;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerMatchingProbe extends HttpServlet {
    @Qualifier @Retention(RUNTIME)
    public @interface Flavor {
        String value();
        @Nonbinding String note() default "";
    }

    @Flavor("mint") public static class Mint {}
    @Flavor(value = "mint", note = "green") public static class Green {}
    @Flavor("apple") public static class Apple {}
    public interface Service<T> {}
    public static class Whole implements Service<Integer> {}

    @Inject BeanContainer api;

    private void checkTypes() {
        Set<Type> types = Set.of(Integer.class);
        if (!api.isMatchingBean(types, Set.of(), Object.class, Set.of())
                || api.isMatchingBean(types, Set.of(), Number.class, Set.of())
                || !api.isMatchingBean(types, Set.of(), Integer.class, Set.of())
                || !api.isMatchingBean(types, Set.of(), int.class, Set.of()))
            throw new AssertionError("bean types");
        if (!api.isMatchingEvent(Integer.class, Set.of(), Number.class, Set.of())
                || api.isMatchingEvent(Number.class, Set.of(), Integer.class, Set.of()))
            throw new AssertionError("event hierarchy");
    }

    private void checkQualifiers() {
        Set<Type> types = Set.of(Mint.class);
        Set<Annotation> mint = Set.of(Mint.class.getAnnotation(Flavor.class));
        Set<Annotation> green = Set.of(Green.class.getAnnotation(Flavor.class));
        Set<Annotation> apple = Set.of(Apple.class.getAnnotation(Flavor.class));
        Set<Annotation> any = Set.of(Any.Literal.INSTANCE);
        Set<Annotation> standard = Set.of(Default.Literal.INSTANCE);
        Set<Annotation> named = Set.of(jakarta.enterprise.inject.literal.NamedLiteral.of("name"));
        if (!api.isMatchingBean(types, Set.of(), Mint.class, standard)
                || !api.isMatchingBean(types, named, Mint.class, Set.of())
                || !api.isMatchingBean(types, any, Mint.class, Set.of())
                || api.isMatchingBean(types, mint, Mint.class, Set.of())
                || !api.isMatchingBean(types, mint, Mint.class, any)
                || !api.isMatchingBean(types, mint, Mint.class, green)
                || api.isMatchingBean(types, mint, Mint.class, apple))
            throw new AssertionError("bean qualifiers");
        if (!api.isMatchingEvent(Mint.class, Set.of(), Mint.class, standard)
                || api.isMatchingEvent(Mint.class, any, Mint.class, standard)
                || !api.isMatchingEvent(Mint.class, mint, Mint.class, Set.of())
                || !api.isMatchingEvent(Mint.class, mint, Mint.class, any)
                || !api.isMatchingEvent(Mint.class, mint, Mint.class, green)
                || api.isMatchingEvent(Mint.class, mint, Mint.class, apple))
            throw new AssertionError("event qualifiers");
    }

    private void checkBounds() {
        Type whole = new TypeLiteral<Service<Integer>>() {}.getType();
        Type text = new TypeLiteral<Service<String>>() {}.getType();
        Type upper = new TypeLiteral<Service<? extends Number>>() {}.getType();
        Type lower = new TypeLiteral<Service<? super Integer>>() {}.getType();
        Type general = new TypeLiteral<Service<Object>>() {}.getType();
        if (!api.isMatchingBean(Set.of(whole), Set.of(), upper, Set.of())
                || api.isMatchingBean(Set.of(text), Set.of(), upper, Set.of())
                || !api.isMatchingBean(Set.of(general), Set.of(), lower, Set.of())
                || api.isMatchingBean(Set.of(text), Set.of(), lower, Set.of()))
            throw new AssertionError("bean bounds");
        if (!api.isMatchingEvent(whole, Set.of(), upper, Set.of())
                || !api.isMatchingEvent(Whole.class, Set.of(), upper, Set.of())
                || api.isMatchingBean(Set.of(Whole.class), Set.of(), upper, Set.of())
                || api.isMatchingEvent(text, Set.of(), upper, Set.of())
                || !api.isMatchingEvent(general, Set.of(), lower, Set.of())
                || api.isMatchingEvent(text, Set.of(), lower, Set.of()))
            throw new AssertionError("event bounds");
        Type wildcard = ((ParameterizedType) upper).getActualTypeArguments()[0];
        if (api.isMatchingEvent(wildcard, Set.of(), Object.class, Set.of())
                || api.isMatchingEvent(upper, Set.of(), Object.class, Set.of())
                || api.isMatchingEvent(Runnable.class, Set.of(), Object.class, Set.of()))
            throw new AssertionError("wildcard event matched");
        try {
            api.isMatchingEvent(Service.class, Set.of(), Object.class, Set.of());
            throw new AssertionError("raw generic event");
        } catch (IllegalArgumentException expected) {}
        try {
            api.isMatchingEvent(Service.class.getTypeParameters()[0], Set.of(), Object.class, Set.of());
            throw new AssertionError("unresolved event type");
        } catch (IllegalArgumentException expected) {}
    }

    private void checkErrors() {
        Set<Annotation> invalid = Set.of(ServletCdiManagerMatchingProbe.class.getAnnotation(Dependent.class));
        try {
            api.isMatchingBean(Set.of(Mint.class), invalid, Apple.class, Set.of());
            throw new AssertionError("invalid bean qualifier");
        } catch (IllegalArgumentException expected) {}
        try {
            api.isMatchingEvent(Mint.class, Set.of(), Apple.class, invalid);
            throw new AssertionError("invalid observer qualifier");
        } catch (IllegalArgumentException expected) {}
        try {
            api.isMatchingBean(null, Set.of(), Mint.class, Set.of());
            throw new AssertionError("null bean types");
        } catch (IllegalArgumentException expected) {}
        try {
            api.isMatchingEvent(Mint.class, null, Mint.class, Set.of());
            throw new AssertionError("null event qualifiers");
        } catch (IllegalArgumentException expected) {}
    }

    public String result() {
        checkTypes();
        checkQualifiers();
        checkBounds();
        checkErrors();
        return "types qualifiers bounds validation";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
