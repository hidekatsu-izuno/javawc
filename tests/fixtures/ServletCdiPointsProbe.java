package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.Annotated;
import jakarta.enterprise.inject.spi.AnnotatedField;
import jakarta.enterprise.inject.spi.AnnotatedType;
import jakarta.enterprise.inject.spi.AnnotatedParameter;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Type;
import java.lang.reflect.TypeVariable;

@Dependent
@WebServlet("/")
public class ServletCdiPointsProbe extends HttpServlet {
    static int created;

    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Route { int value(); }

    public interface Marker<U> {}
    @Dependent public static class Local implements Marker<String> {
        public Local() { created++; }
    }
    @Dependent @Route(7) public static class Remote {
        public Remote() { created++; }
    }
    public static abstract class Parent<T> {
        @Inject T inherited;
        @Inject void overridden(Local local) {}
    }
    @Dependent public static class Consumer extends Parent<Local> {
        @Override void overridden(Local local) {}
        private String label;
        private String label() { return label; }
        private Consumer() {}
        @Inject transient @Route(7) Remote endpoint;
        @Inject public Consumer(Local local) { created++; }
        @Inject void configure(Local local, @Route(7) Remote remote) {}
    }

    public static class Product {
        Product(Remote remote) { created++; }
    }
    @Dependent public static class Maker {
        @Inject Local factoryDependency;
        public Maker() { created++; }
        @Produces Product make(@Route(7) Remote remote) { return new Product(remote); }
    }

    @Inject Instance<Consumer> consumers;
    @Inject Instance<Product> products;
    @Inject Instance<Local> locals;

    private static String typeName(Type type) {
        if (type == Local.class) return "Local";
        if (type == Remote.class) return "Remote";
        if (type == Consumer.class) return "Consumer";
        if (type == Parent.class) return "Parent";
        if (type == Product.class) return "Product";
        if (type == Maker.class) return "Maker";
        if (type == void.class) return "void";
        if (type == String.class) return "String";
        if (type == Marker.class) return "Marker";
        if (type instanceof TypeVariable<?> variable) return variable.getName();
        throw new AssertionError("unexpected type");
    }

    // All tested closures have at most one parameterized supertype.
    private static String closure(Annotated site) {
        var base = site.getBaseType();
        var types = site.getTypeClosure();
        String generic = "-";
        for (var type : types) {
            if (type instanceof ParameterizedType p) {
                generic = typeName(p.getRawType()) + "<" + typeName(p.getActualTypeArguments()[0]) + ">";
            }
        }
        return typeName(base) + "[" + types.size() + "/" + types.contains(base)
                + "/" + types.contains(Object.class) + "/" + generic + "]";
    }

    private static String members(AnnotatedType<?> type) {
        boolean endpoint = false, inherited = false, label = false;
        for (var field : type.getFields()) {
            String name = field.getJavaMember().getName();
            if (name.equals("endpoint")) endpoint = true;
            if (name.equals("inherited")) inherited = true;
            if (name.equals("label")) label = true;
        }
        boolean configure = false, getter = false, parent = false, child = false;
        for (var method : type.getMethods()) {
            var member = method.getJavaMember();
            if (member.getName().equals("configure")) configure = true;
            if (member.getName().equals("label")) getter = true;
            if (member.getName().equals("overridden")) {
                if (member.getDeclaringClass() == Parent.class) parent = true;
                if (member.getDeclaringClass() == Consumer.class) child = true;
            }
        }
        boolean noArgs = false, injected = false;
        for (var constructor : type.getConstructors()) {
            if (constructor.getParameters().isEmpty()) noArgs = true;
            if (constructor.getParameters().size() == 1) injected = true;
        }
        return " fields=" + endpoint + inherited + label + " methods=" + configure + getter
                + parent + child + " constructors=" + noArgs + injected;
    }

    private String describe(Bean<?> bean) {
        // Distinguish a producer's parameters from its declaring bean's fields.
        String inherited = "-", field = "-", constructor = "-", first = "-", second = "-", producer = "-";
        var points = bean.getInjectionPoints();
        if (!points.equals(bean.getInjectionPoints())) throw new AssertionError("unstable points");
        for (InjectionPoint point : points) {
            var member = point.getMember();
            String name = member.getName();
            int qualifier = -1;
            var qualifiers = point.getQualifiers();
            for (var annotation : qualifiers) {
                if (annotation instanceof Default) qualifier = 0;
                if (annotation instanceof Route route) qualifier = route.value();
            }
            String value = name + "/" + (point.getBean() == bean)
                    + "/" + (member.getDeclaringClass() == bean.getBeanClass())
                    + "/" + (point.getType() == Local.class) + (point.getType() == Remote.class)
                    + "/" + qualifiers.size() + "/" + qualifier
                    + "/" + point.isTransient() + "/" + point.isDelegate();
            var site = point.getAnnotated();
            var annotatedMember = site instanceof AnnotatedField<?> f
                    ? f : ((AnnotatedParameter<?>) site).getDeclaringCallable();
            var declaring = annotatedMember.getDeclaringType();
            value += "/" + closure(site) + "/" + closure(annotatedMember)
                    + "/" + typeName(declaring.getJavaClass()) + "/" + closure(declaring);
            if (site instanceof AnnotatedField<?> annotated) {
                if (name.equals("inherited")) {
                    inherited = value;
                } else {
                    field = value + "/" + annotated.getJavaMember().getName()
                            + "/" + annotated.isAnnotationPresent(Inject.class)
                            + "/" + annotated.getAnnotation(Route.class).value()
                            + members(declaring);
                }
            } else {
                var parameter = (AnnotatedParameter<?>) point.getAnnotated();
                int index = parameter.getPosition();
                if (parameter.getDeclaringCallable().getParameters().get(index) != parameter)
                    throw new AssertionError("parameter identity");
                value += "/" + index;
                if (name.equals("configure")) {
                    if (index == 0) first = value;
                    else second = value;
                } else if (name.equals("make")) producer = value;
                else constructor = value;
            }
        }
        return points.size() + " " + inherited + " " + field + " " + constructor + " " + first + " " + second + " " + producer;
    }

    public String result() {
        return describe(consumers.getHandle().getBean()) + " " + describe(products.getHandle().getBean())
                + " empty=" + locals.getHandle().getBean().getInjectionPoints().size() + " created=" + created;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
