package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.AmbiguousResolutionException;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.util.TypeLiteral;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.reflect.Type;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerWildcardsProbe extends HttpServlet {
    private static int created;

    @Qualifier @Retention(RUNTIME)
    public @interface Special {}

    public interface Service<T> {}

    @Dependent public static class Text implements Service<String> {
        public Text() { ++created; }
    }
    @Dependent public static class Whole implements Service<Integer> {
        public Whole() { ++created; }
    }
    @Dependent public static class General implements Service<Object> {
        public General() { ++created; }
    }
    @Dependent @Special public static class Decimal implements Service<Double> {
        public Decimal() { ++created; }
    }

    public static class Types {
        public Service<?> all;
        public Service<? extends Number> numbers;
        public Service<? super Integer> parents;
        public Service<String> text;
        public Service<? extends CharSequence> characters;
    }

    @Inject BeanManager manager;

    private void check(Type all, Type numbers, Type parents, Type text) {
        int before = created;
        if (manager.getBeans(all).size() != 3
                || manager.getBeans(all, Default.Literal.INSTANCE).size() != 3
                || manager.getBeans(all, Any.Literal.INSTANCE).size() != 4)
            throw new AssertionError("unbounded wildcard");
        var matches = manager.getBeans(numbers);
        if (matches.size() != 1 || manager.getBeans(numbers, Any.Literal.INSTANCE).size() != 2)
            throw new AssertionError("upper bound");
        var whole = manager.resolve(matches);
        if (whole.getBeanClass() != Whole.class) throw new AssertionError("upper selection");
        var lower = manager.getBeans(parents);
        if (lower.size() != 2) throw new AssertionError("lower bound");
        for (var bean : lower) {
            if (bean.getBeanClass() != Whole.class && bean.getBeanClass() != General.class)
                throw new AssertionError("lower selection");
        }
        try {
            manager.resolve(lower);
            throw new AssertionError("expected ambiguity");
        } catch (AmbiguousResolutionException expected) {}
        if (manager.resolve(manager.getBeans(text)).getBeanClass() != Text.class || created != before)
            throw new AssertionError("exact selection or eager creation");
        var context = manager.createCreationalContext(whole);
        try {
            manager.getReference(whole, text, context);
            throw new AssertionError("incompatible type accepted");
        } catch (IllegalArgumentException expected) {}
        if (!(manager.getReference(whole, numbers, context) instanceof Whole) || created != before + 1)
            throw new AssertionError("wildcard reference");
        context.release();
    }

    public String result() {
        // Keep these bounds exclusive to one reflection source each.
        var general = new TypeLiteral<Service<? super Double>>() {}.getType();
        if (manager.resolve(manager.getBeans(general)).getBeanClass() != General.class)
            throw new AssertionError("literal-only bound");
        check(new TypeLiteral<Service<?>>() {}.getType(),
              new TypeLiteral<Service<? extends Number>>() {}.getType(),
              new TypeLiteral<Service<? super Integer>>() {}.getType(),
              new TypeLiteral<Service<String>>() {}.getType());
        try {
            var characters = Types.class.getField("characters").getGenericType();
            if (manager.resolve(manager.getBeans(characters)).getBeanClass() != Text.class)
                throw new AssertionError("field-only bound");
            check(Types.class.getField("all").getGenericType(),
                  Types.class.getField("numbers").getGenericType(),
                  Types.class.getField("parents").getGenericType(),
                  Types.class.getField("text").getGenericType());
        } catch (NoSuchFieldException e) {
            throw new AssertionError(e);
        }
        return "exact upper lower qualified lazy reference";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
