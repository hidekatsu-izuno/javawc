package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.spi.InjectionPoint;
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
import java.lang.reflect.ParameterizedType;

@Dependent
@WebServlet("/")
public class ServletCdiSelectedPointProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME) @Repeatable(Tags.class)
    public @interface Tag { int value(); }
    @Retention(RetentionPolicy.RUNTIME) public @interface Tags { Tag[] value(); }
    @Qualifier @Retention(RetentionPolicy.RUNTIME) public @interface Mark {}

    @Tag(1) @Mark public static class One {}
    @Tag(2) public static class Two {}

    public interface Base { InjectionPoint site(); }
    public interface Typed<T> extends Base {}
    @Dependent @Tag(1) @Tag(2) @Mark
    public static class Child implements Typed<String> {
        @Inject InjectionPoint point;
        int destroyed;
        @jakarta.annotation.PreDestroy void close() { destroyed++; }
        public InjectionPoint site() { return point; }
    }

    @Inject @Any transient Instance<Base> items;
    int requests;

    void check(Base value, Class<?> expected, int tags, boolean marked) {
        var point = value.site();
        if (point == null || point.getBean().getBeanClass() != ServletCdiSelectedPointProbe.class
                || !point.getMember().getName().equals("items") || !point.isTransient())
            throw new AssertionError("lost injection site");
        var declared = (ParameterizedType) point.getAnnotated().getBaseType();
        if (declared.getRawType() != Instance.class || declared.getActualTypeArguments()[0] != Base.class)
            throw new AssertionError("modified declaration");
        if (expected == Typed.class) {
            var selected = (ParameterizedType) point.getType();
            if (selected.getRawType() != Typed.class || selected.getActualTypeArguments()[0] != String.class)
                throw new AssertionError("wrong selected generic type");
        } else if (point.getType() != expected) {
            throw new AssertionError("wrong selected class");
        }
        int bits = 0;
        for (Annotation qualifier : point.getQualifiers()) {
            int bit;
            if (qualifier instanceof Any) bit = 4;
            else if (qualifier instanceof Mark) bit = 8;
            else if (qualifier instanceof Tag tag) bit = tag.value();
            else throw new AssertionError("unexpected qualifier");
            if ((bits & bit) != 0) throw new AssertionError("duplicate qualifier");
            bits |= bit;
        }
        if (bits != (4 | tags | (marked ? 8 : 0)))
            throw new AssertionError("wrong qualifiers " + bits);
    }

    public String result() {
        var one = One.class.getAnnotation(Tag.class);
        var two = Two.class.getAnnotation(Tag.class);
        var mark = One.class.getAnnotation(Mark.class);
        Annotation[] qualifiers = {one};
        var parent = items.select(qualifiers);
        qualifiers[0] = two;
        var child = parent.select(Child.class, mark).select(two);
        var sibling = items.select(new TypeLiteral<Typed<String>>() {}, two);
        Child product = child.get();
        check(product, Child.class, 3, true);
        items.destroy(product);
        if (product.destroyed != 1) throw new AssertionError("parent destruction");
        check(child.select(one).get(), Child.class, 3, true);
        check(parent.get(), Base.class, 1, false);
        check(sibling.get(), Typed.class, 2, false);
        check(child.iterator().next(), Child.class, 3, true);
        check(sibling.select(one).get(), Typed.class, 3, false);
        // BEGIN CDI 4
        Child held;
        try (var handle = child.getHandle()) {
            held = handle.get();
            check(held, Child.class, 3, true);
            handle.destroy();
        }
        if (held.destroyed != 1) throw new AssertionError("handle destruction");
        // END CDI 4
        check(items.get(), Base.class, 0, false);
        return "selected injection point " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
