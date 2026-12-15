package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.literal.NamedLiteral;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.util.AnnotationLiteral;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.interceptor.InterceptorBinding;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerEquivalenceProbe extends HttpServlet {
    @Qualifier @Retention(RUNTIME)
    public @interface Flavor {
        String value() default "mint";
        @Nonbinding String note() default "";
    }

    @InterceptorBinding @Retention(RUNTIME)
    public @interface Logged {
        int level() default 2;
        @Nonbinding String label() default "";
    }

    public static class Mint extends AnnotationLiteral<Flavor> implements Flavor {
        public String value() { return "mint"; }
        public String note() { return "literal"; }
    }

    @Flavor @Logged public static class First {}
    @Flavor(value = "mint", note = "green") @Logged(level = 2, label = "audit")
    public static class Second {}
    @Flavor("apple") @Logged(level = 3) public static class Third {}

    @Inject BeanManager manager;

    public String result() {
        Flavor a = First.class.getAnnotation(Flavor.class);
        Flavor b = Second.class.getAnnotation(Flavor.class);
        Flavor c = Third.class.getAnnotation(Flavor.class);
        Mint literal = new Mint();
        if (literal.equals(a) || !literal.equals(new Mint())
                || literal.hashCode() != new Mint().hashCode())
            throw new AssertionError("Java equality must include nonbinding members");
        if (!manager.areQualifiersEquivalent(a, b)
                || manager.areQualifiersEquivalent(NamedLiteral.of("red"), NamedLiteral.of("blue"))
                || !manager.areQualifiersEquivalent(NamedLiteral.of("mint"), NamedLiteral.of("mint"))
                || !manager.areQualifiersEquivalent(literal, a)
                || manager.areQualifiersEquivalent(a, c)
                || manager.areQualifiersEquivalent(a, Default.Literal.INSTANCE)
                || !manager.areQualifiersEquivalent(Any.Literal.INSTANCE, Any.Literal.INSTANCE)
                || manager.areQualifiersEquivalent(Default.Literal.INSTANCE, Any.Literal.INSTANCE))
            throw new AssertionError("qualifier equivalence");

        // Weld includes Class identity, so compare hashes within each runtime.
        int qualifier = manager.getQualifierHashCode(a);
        int expectedQualifier = 31 * (31 + Flavor.class.hashCode())
                + ("value".hashCode() ^ "mint".hashCode());
        if (qualifier != expectedQualifier || qualifier != manager.getQualifierHashCode(b)
                || qualifier != manager.getQualifierHashCode(literal)
                || qualifier == manager.getQualifierHashCode(c))
            throw new AssertionError("qualifier hash");

        Logged first = First.class.getAnnotation(Logged.class);
        Logged second = Second.class.getAnnotation(Logged.class);
        Logged third = Third.class.getAnnotation(Logged.class);
        if (!manager.areInterceptorBindingsEquivalent(first, second)
                || manager.areInterceptorBindingsEquivalent(first, third))
            throw new AssertionError("interceptor binding equivalence");
        int binding = manager.getInterceptorBindingHashCode(first);
        int expectedBinding = 31 * (31 + Logged.class.hashCode()) + ("level".hashCode() ^ 2);
        if (binding != expectedBinding || binding != manager.getInterceptorBindingHashCode(second)
                || binding == manager.getInterceptorBindingHashCode(third))
            throw new AssertionError("interceptor binding hash");

        try {
            manager.areQualifiersEquivalent(a, first);
            throw new AssertionError("binding accepted as qualifier");
        } catch (IllegalArgumentException expected) {}
        try {
            manager.getInterceptorBindingHashCode(a);
            throw new AssertionError("qualifier accepted as binding");
        } catch (IllegalArgumentException expected) {}
        return "qualifiers bindings hashes rejected";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
