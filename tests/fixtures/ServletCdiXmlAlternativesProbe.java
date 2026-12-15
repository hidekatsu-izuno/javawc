package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Alternative;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Stereotype;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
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
public class ServletCdiXmlAlternativesProbe extends HttpServlet {
    public interface Mixed {}
    @Dependent @Alternative @jakarta.annotation.Priority(42)
    public static class Ranked implements Mixed {}
    @Dependent @Alternative public static class Unranked implements Mixed {}
    @Inject Instance<Mixed> mixed;

    public interface Service {}
    @Dependent public static class DefaultService implements Service {}
    @Dependent @Alternative public static class Disabled implements Service {}
    @Dependent @Alternative public static class Selected implements Service {
        @Produces public Product produce() { return new Product("selected"); }
    }

    public static class Product {
        final String name;
        Product(String name) { this.name = name; }
    }
    @Dependent public static class Factory {
        @Produces public Product produce() { return new Product("default"); }
    }

    @Stereotype @Alternative @Dependent @Target(TYPE) @Retention(RUNTIME)
    public @interface Preferred {}
    public interface Tool {}
    @Dependent public static class DefaultTool implements Tool {}
    @Preferred public static class SelectedTool implements Tool {}

    // The test packages this class in its own bean archive with no alternatives.
    @Dependent public static class Library {
        @Inject Service service;
        @Inject Instance<Service> services;
        @Inject BeanManager manager;
        public boolean isolated() {
            return service instanceof DefaultService && services.get() instanceof DefaultService
                && manager.getBeans(Service.class).size() == 1
                && manager.getBeans(Selected.class).isEmpty();
        }
    }

    @Inject Library library;
    @Inject Service service;
    @Inject Instance<Service> services;
    @Inject Tool tool;
    @Inject Instance<Tool> tools;
    @Inject Product product;
    @Inject BeanManager manager;

    private void check(Class<?> type, Class<?> winner) {
        var beans = manager.getBeans(type);
        if (beans.size() != 2) throw new AssertionError("unexpected candidates for " + type);
        var bean = manager.resolve(beans);
        // Only the declaring class carries @Alternative on the product path.
        if (bean.isAlternative() != (type != Product.class) || bean.getBeanClass() != winner)
            throw new AssertionError("wrong alternative for " + type);
    }

    public String result() {
        if (!(service instanceof Selected) || !services.isResolvable() || !(services.get() instanceof Selected))
            throw new AssertionError("class alternative");
        if (!(tool instanceof SelectedTool) || !tools.isResolvable() || !(tools.get() instanceof SelectedTool))
            throw new AssertionError("stereotype alternative");
        if (!product.name.equals("selected")) throw new AssertionError("producer selection");
        if (!manager.getBeans(Disabled.class).isEmpty() || !services.select(Disabled.class).isUnsatisfied())
            throw new AssertionError("disabled alternative");
        check(Service.class, Selected.class);
        check(Tool.class, SelectedTool.class);
        check(Product.class, Selected.class);
        if (!mixed.isAmbiguous() || !mixed.select(Ranked.class).isResolvable()
                || !manager.createInstance().select(Mixed.class).isAmbiguous())
            throw new AssertionError("mixed priority ambiguity");
        try {
            manager.resolve(manager.getBeans(Mixed.class));
            throw new AssertionError("missing ambiguity");
        } catch (jakarta.enterprise.inject.AmbiguousResolutionException expected) {}
        if (!library.isolated()) throw new AssertionError("alternative leaked into library");
        return "class stereotype producer disabled isolated";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
