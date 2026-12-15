package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.spi.AfterTypeDiscovery;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.BeforeBeanDiscovery;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.ProcessAnnotatedType;
import jakarta.enterprise.inject.spi.WithAnnotations;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionTypesProbe extends HttpServlet {
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Mark { int value(); }

    @Dependent public static class Base {
        protected long inherited;
    }

    @Dependent public static class Child extends Base {
        @Mark(1) private String text;
    }

    public static class Inherited extends Base {}

    @Mark(3) public static class Unscoped {}

    @Dependent @Mark(2) public static class Tagged {}
    @Mark(4) @Retention(RetentionPolicy.RUNTIME) public @interface Meta {}
    @Dependent @Meta public static class MetaTagged {}
    @Dependent public static class Parameter { void run(@Mark(5) String text) {} }
    @Dependent public static class Constructor { @Mark(6) public Constructor() {} }
    @Dependent public static class Other {}

    public static class Registered implements Extension {
        int phase;
        int exact;
        int base;
        int marked;
        int requests;

        void before(@Observes BeforeBeanDiscovery event) {
            if (phase != 0) throw new AssertionError("before");
            phase = 1;
        }

        void exact(@Observes ProcessAnnotatedType<Base> event) {
            if (phase != 1 || event.getAnnotatedType().getJavaClass() != Base.class)
                throw new AssertionError("exact");
            exact++;
        }

        void family(@Observes ProcessAnnotatedType<? extends Base> event) {
            if (phase != 1) throw new AssertionError("family order");
            Class<?> type = event.getAnnotatedType().getJavaClass();
            if (type == Base.class) base += 1;
            else if (type == Child.class) base += 10;
            else if (type == Inherited.class) base += 100;
            else throw new AssertionError(type.getName());
        }

        void tagged(@Observes @WithAnnotations(Mark.class) ProcessAnnotatedType<?> event) {
            if (phase != 1) throw new AssertionError("tagged order");
            var type = event.getAnnotatedType();
            if (type.getJavaClass() == MetaTagged.class) {
                if (!type.isAnnotationPresent(Meta.class)) throw new AssertionError("meta");
                marked += 100;
            } else if (type.getJavaClass() == Parameter.class) {
                var parameter = type.getMethods().iterator().next().getParameters().get(0);
                if (parameter.getAnnotation(Mark.class).value() != 5) throw new AssertionError("parameter");
                marked += 1000;
            } else if (type.getJavaClass() == Constructor.class) {
                var constructor = type.getConstructors().iterator().next();
                if (constructor.getAnnotation(Mark.class).value() != 6) throw new AssertionError("constructor");
                marked += 10000;
            } else if (type.getJavaClass() == Tagged.class) {
                if (type.getAnnotation(Mark.class).value() != 2) throw new AssertionError("type");
                marked += 1;
            } else if (type.getJavaClass() == Child.class) {
                int seen = 0;
                for (var field : type.getFields()) {
                    if (field.getJavaMember().getDeclaringClass() == Base.class
                            && field.getBaseType() == long.class) seen |= 1;
                    if (field.isAnnotationPresent(Mark.class)
                            && field.getAnnotation(Mark.class).value() == 1
                            && field.getJavaMember().getName().equals("text")
                            && field.getBaseType() == String.class) seen |= 2;
                }
                if (seen != 3 || type.getFields().size() != 2) throw new AssertionError("fields");
                marked += 10;
            } else throw new AssertionError(type.getJavaClass().getName());
        }

        void after(@Observes AfterTypeDiscovery event) {
            if (phase != 1 || exact != 1 || base != 111 || marked != 11111)
                throw new AssertionError("type discovery " + phase + " " + base + " " + marked);
            phase = 2;
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered extension = manager.getExtension(Registered.class);
        if (extension.phase != 2) throw new AssertionError("incomplete discovery");
        return "extension types " + ++extension.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
