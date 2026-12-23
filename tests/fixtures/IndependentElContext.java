import jakarta.el.ELResolver;
import jakarta.el.StandardELContext;

// This reference must not make a JSP use the generic resolver chain.
public final class IndependentElContext {
    // A mention in a method name and unrelated reflection are not a JSP type reference.
    public static java.lang.reflect.Method lookup() throws NoSuchMethodException {
        return IndependentElContext.class.getMethod("notJspApplicationContext");
    }

    public static String notJspApplicationContext() { return "independent"; }

    public static void configure(StandardELContext context, ELResolver resolver) {
        context.addELResolver(resolver);
    }
}
