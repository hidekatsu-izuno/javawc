package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.inject.Alternative;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Stereotype;
import jakarta.enterprise.inject.Typed;
import jakarta.enterprise.inject.Vetoed;
import jakarta.enterprise.inject.spi.BeanAttributes;
import jakarta.enterprise.inject.spi.DefinitionException;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.Target;
import static java.lang.annotation.ElementType.TYPE;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerAttributesProbe extends HttpServlet {
    @Qualifier @Retention(RUNTIME)
    public @interface Flavor { String value(); }

    @Stereotype @Alternative @RequestScoped @Named @Target(TYPE) @Retention(RUNTIME)
    public @interface Preferred {}

    public interface Item {}
    public interface Box<T> {}
    @Typed(Box.class) public static class StringBox implements Box<String> {}

    // No bean-defining annotation. Attribute creation must work without registration.
    @Named public static class Plain implements Item {
        public Plain(int ignored) { throw new AssertionError("constructed"); }
    }

    @Preferred @Typed(Item.class)
    public static class Selected implements Item {}

    @Dependent public static class Factory {
        @Produces @Named @Flavor("mint") @Typed(Item.class) Plain sample;
        @Produces @Named @RequestScoped Plain getProduct() {
            throw new AssertionError("invoked producer");
        }
    }

    @Dependent public static class Names {
        @Produces @Named Plain Product() { throw new AssertionError(); }
        @Produces @Named Plain getURL() { throw new AssertionError(); }
        @Produces @Named Plain isText() { throw new AssertionError(); }
        @Produces @Named("explicit") Plain getOther() { throw new AssertionError(); }
    }

    @Stereotype @Dependent @Target(TYPE) @Retention(RUNTIME)
    public @interface First {}

    @Stereotype @RequestScoped @Target(TYPE) @Retention(RUNTIME)
    public @interface Second {}

    // Exclude these definitions from discovery so only the SPI evaluates them.
    @Vetoed @First @Second public static class ConflictingDefaults {}
    @Vetoed @First @Second @ApplicationScoped public static class ExplicitScope {}
    @Vetoed @Dependent @RequestScoped public static class TwoScopes {}
    @Vetoed @Typed({Object.class, String.class}) public static class BadType {}
    @Vetoed @Typed({Object.class, Object.class}) public static class RepeatedType {}
    @Vetoed public static class InvalidFactory {
        @Produces @Typed(String.class) Plain bad;
        @Produces @Dependent @RequestScoped Plain two;
    }

    @Inject BeanManager manager;

    private void invalid(Class<?> type) {
        var annotated = manager.createAnnotatedType(type);
        try {
            manager.createBeanAttributes(annotated);
            throw new AssertionError(type.getName());
        } catch (DefinitionException expected) {
            // The invalid declaration is discovered only at attribute creation.
        }
    }

    @Dependent
    public static class GenericFactory {
        @Produces @Named @Dependent public <T> java.util.List<T> elements() {
            throw new AssertionError("invoked generic producer");
        }
    }

    @Dependent public static class TypedFactory {
        @Produces @Named @Typed(int.class) int quantity = 7;
        @Produces @Named @Typed(String[].class) String[] labels = { "ok" };
        @Produces @Named @Typed(long[].class) long[] ids = { 42 };
    }

    @Inject @Named("quantity") Integer boxed;
    @Inject @Named("labels") String[] labels;
    @Inject @Named("ids") long[] ids;

    private void validation() {
        if (boxed != 7 || !"ok".equals(labels[0]) || ids[0] != 42)
            throw new AssertionError("typed injection");
        int fields = 0;
        for (var field : manager.createAnnotatedType(TypedFactory.class).getFields()) {
            var declared = manager.createBeanAttributes(field).getTypes();
            var registeredTypes = manager.getBeans(field.getJavaMember().getName())
                    .iterator().next().getTypes();
            if (!declared.equals(registeredTypes) || declared.size() != 2
                    || !declared.contains(Object.class)
                    || !declared.contains(field.getJavaMember().getType()))
                throw new AssertionError("typed product " + field.getJavaMember().getName());
            fields++;
        }
        if (fields != 3) throw new AssertionError("typed fields");
        var method = manager.createAnnotatedType(GenericFactory.class).getMethods().iterator().next();
        var produced = manager.createBeanAttributes(method).getTypes();
        var registered = manager.getBeans("elements").iterator().next().getTypes();
        if (!registered.equals(produced) || !produced.contains(method.getJavaMember().getGenericReturnType())
                || !produced.contains(Object.class))
            throw new AssertionError("producer method type variable");
        // Both Collection<T> and Iterable<T> must retain the producer's T.
        int projected = 0;
        for (var type : registered) {
            if (type instanceof java.lang.reflect.ParameterizedType p
                    && (p.getRawType() == Iterable.class || p.getRawType() == java.util.Collection.class)) {
                if (!p.getActualTypeArguments()[0].equals(method.getJavaMember().getTypeParameters()[0]))
                    throw new AssertionError("inherited producer type variable");
                projected++;
            }
        }
        if (projected != 2) throw new AssertionError("missing producer supertypes");
        var generic = manager.createBeanAttributes(manager.createAnnotatedType(StringBox.class)).getTypes();
        boolean found = false;
        for (var type : generic) {
            if (type instanceof java.lang.reflect.ParameterizedType p && p.getRawType() == Box.class
                    && p.getActualTypeArguments()[0] == String.class) found = true;
        }
        if (!found || generic.size() != 2 || !generic.contains(Object.class))
            throw new AssertionError("generic type");
        invalid(ConflictingDefaults.class);
        invalid(TwoScopes.class);
        invalid(BadType.class);
        int rejected = 0;
        for (var field : manager.createAnnotatedType(InvalidFactory.class).getFields()) {
            try {
                manager.createBeanAttributes(field);
                throw new AssertionError(field.getJavaMember().getName());
            } catch (DefinitionException expected) {
                rejected++;
            }
        }
        if (rejected != 2) throw new AssertionError("invalid fields");
        if (manager.createBeanAttributes(manager.createAnnotatedType(ExplicitScope.class))
                .getScope() != ApplicationScoped.class) throw new AssertionError("explicit scope");
        var types = manager.createBeanAttributes(manager.createAnnotatedType(RepeatedType.class)).getTypes();
        if (types.size() != 1 || !types.contains(Object.class)) throw new AssertionError("duplicate type");
    }

    private static void check(BeanAttributes<?> attributes, String name, boolean limited,
                              boolean request, boolean preferred, boolean flavored) {
        if (!name.equals(attributes.getName()) || attributes.isAlternative() != preferred
                || attributes.getScope() != (request ? RequestScoped.class : Dependent.class))
            throw new AssertionError(name + " attributes");
        var stereotypes = attributes.getStereotypes();
        if (stereotypes.size() != (preferred ? 1 : 0) || stereotypes.contains(Preferred.class) != preferred)
            throw new AssertionError(name + " stereotypes");
        var types = attributes.getTypes();
        if (!types.contains(Item.class) || !types.contains(Object.class)
                || types.size() != (limited ? 2 : 3) || types.contains(Plain.class) == limited)
            throw new AssertionError(name + " types");
        int seen = 0;
        for (var qualifier : attributes.getQualifiers()) {
            if (qualifier.annotationType() == Any.class) seen |= 1;
            if (qualifier.annotationType() == Default.class) seen |= 2;
            if (qualifier instanceof Named named && name.equals(named.value())) seen |= 4;
            if (qualifier instanceof Flavor flavor && "mint".equals(flavor.value())) seen |= 8;
        }
        // @Named on a stereotype supplies the name without adding a qualifier.
        int expected = preferred ? 3 : flavored ? 13 : 7;
        if (attributes.getQualifiers().size() != (preferred ? 2 : 3) || seen != expected)
            throw new AssertionError(name + " qualifiers");
    }

    public String result() {
        check(manager.createBeanAttributes(manager.createAnnotatedType(Plain.class)),
                "plain", false, false, false, false);
        check(manager.createBeanAttributes(manager.createAnnotatedType(Selected.class)),
                "selected", true, true, true, false);
        var factory = manager.createAnnotatedType(Factory.class);
        check(manager.createBeanAttributes(factory.getFields().iterator().next()),
                "sample", true, false, false, true);
        check(manager.createBeanAttributes(factory.getMethods().iterator().next()),
                "product", false, true, false, false);
        int methods = 0;
        for (var method : manager.createAnnotatedType(Names.class).getMethods()) {
            String name = switch (method.getJavaMember().getName()) {
                case "Product" -> "Product";
                case "getURL" -> "URL";
                case "isText" -> "text";
                case "getOther" -> "explicit";
                default -> throw new AssertionError();
            };
            check(manager.createBeanAttributes(method), name, false, false, false, false);
            methods++;
        }
        if (methods != 4) throw new AssertionError("methods");
        validation();
        return "type stereotype field method qualifiers";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
