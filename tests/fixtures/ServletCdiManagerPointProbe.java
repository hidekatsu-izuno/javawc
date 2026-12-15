package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.AmbiguousResolutionException;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.UnsatisfiedResolutionException;
import jakarta.enterprise.inject.spi.Annotated;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.reflect.Member;
import java.lang.reflect.ParameterizedType;
import java.util.List;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerPointProbe extends HttpServlet {
    @Qualifier @Retention(RUNTIME)
    public @interface Flavor { String value() default "mint"; }

    private static int destroyed;

    public interface Service { int value(); }
    @Dependent @Flavor("lime")
    public static class Lime implements Service {
        public int value() { return 42; }
        @PreDestroy void close() { ++destroyed; }
    }

    @Dependent
    public static class Other implements Service {
        public int value() { return -1; }
    }

    public static class Plain {
        @Inject @Flavor("berry") transient List<String> fruit;
        @Inject @Flavor("lime") Service service;
        @Any Service either;
        String plain;
        @Inject public Plain(@Flavor String choice) {}
        @Inject void set(String value, @Flavor("apple") String extra) {}
    }

    @Inject BeanManager manager;

    private void check(InjectionPoint point, Annotated site, Member member, boolean trans, String flavor) {
        if (point.getBean() != null || point.isDelegate() || point.isTransient() != trans
                || !point.getType().equals(site.getBaseType()) || !point.getMember().equals(member)
                || point.getAnnotated() != site)
            throw new AssertionError("injection point metadata " + member.getName());
        if (point.getQualifiers().size() != 1) throw new AssertionError("qualifier count");
        var qualifier = point.getQualifiers().iterator().next();
        if (flavor == null) {
            if (qualifier.annotationType() != Default.class) throw new AssertionError("default");
        } else if (qualifier.annotationType() != Flavor.class || !((Flavor) qualifier).value().equals(flavor))
            throw new AssertionError("explicit qualifier");
    }

    public String result() {
        var type = manager.createAnnotatedType(Plain.class);
        int fields = 0;
        for (var field : type.getFields()) {
            var point = manager.createInjectionPoint(field);
            if (field.getJavaMember().getName().equals("fruit")) {
                check(point, field, field.getJavaMember(), true, "berry");
                var generic = (ParameterizedType) point.getType();
                if (generic.getRawType() != List.class || generic.getActualTypeArguments()[0] != String.class)
                    throw new AssertionError("generic field");
                fields |= 1;
            } else if (field.getJavaMember().getName().equals("service")) {
                check(point, field, field.getJavaMember(), false, "lime");
                int before = destroyed;
                var context = manager.createCreationalContext(null);
                var service = (Service) manager.getInjectableReference(point, context);
                if (service.value() != 42 || destroyed != before) throw new AssertionError("reference");
                context.release();
                if (destroyed != before + 1) throw new AssertionError("dependent destruction");
                fields |= 4;
            } else if (field.getJavaMember().getName().equals("either")) {
                var context = manager.createCreationalContext(null);
                try {
                    manager.getInjectableReference(point, context);
                    throw new AssertionError("ambiguous reference");
                } catch (AmbiguousResolutionException expected) {
                    context.release();
                }
                fields |= 8;
            } else {
                check(point, field, field.getJavaMember(), false, null);
                var context = manager.createCreationalContext(null);
                try {
                    manager.getInjectableReference(point, context);
                    throw new AssertionError("unresolved reference");
                } catch (UnsatisfiedResolutionException expected) {
                    context.release();
                }
                fields |= 2;
            }
        }
        if (fields != 15) throw new AssertionError("incomplete field set");
        var method = type.getMethods().iterator().next();
        var first = method.getParameters().get(0);
        var second = method.getParameters().get(1);
        check(manager.createInjectionPoint(first), first, method.getJavaMember(), false, null);
        check(manager.createInjectionPoint(second), second, method.getJavaMember(), false, "apple");
        var constructor = type.getConstructors().iterator().next();
        var choice = constructor.getParameters().get(0);
        check(manager.createInjectionPoint(choice), choice, constructor.getJavaMember(), false, "mint");
        return "fields qualifiers transient generic method constructor";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
