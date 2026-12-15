package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Typed;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.Enhancement;
import jakarta.enterprise.inject.build.compatible.spi.FieldConfig;
import jakarta.enterprise.inject.build.compatible.spi.MethodConfig;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiInheritedProbe extends HttpServlet {
    @Retention(RetentionPolicy.RUNTIME) public @interface Wire {}
    @Qualifier @Retention(RetentionPolicy.RUNTIME) public @interface Special {}
    @Dependent public static class Value {}
    @Dependent @Special public static class Extra extends Value {}

    @Dependent public static class Parent {
        @Wire private Value field;
        private int initialized;

        private void init(Value value) {
            if (field == null || field instanceof Extra || !(value instanceof Extra)) throw new AssertionError("missing field");
            initialized += 2;
        }

        protected void overridden(Value value) { throw new AssertionError("parent override"); }
        public int result() { return initialized + (field == null ? 0 : 1); }
    }

    @Dependent @Typed(Child.class) public static class Child extends Parent {
        private Value field;
        @Override protected void overridden(Value value) { throw new AssertionError("child override"); }
    }

    @Dependent @Typed(Sibling.class) public static class Sibling extends Parent {}

    public static class Extension implements BuildCompatibleExtension {
        private static final String PARENT = "probe.ServletCdiInheritedProbe$Parent";
        private static final String CHILD = "probe.ServletCdiInheritedProbe$Child";

        @Enhancement(types = Child.class, withAnnotations = Wire.class)
        public void field(FieldConfig config, Messages messages) {
            var field = config.info();
            if (!field.name().equals("field")) return;
            if (field.declaringClass().name().equals(PARENT)) {
                config.addAnnotation(Inject.class);
                messages.info("inherited-parent-field");
            } else if (field.declaringClass().name().equals(CHILD)) {
                messages.info("inherited-child-field");
            }
        }

        @Enhancement(types = Child.class, withAnnotations = Wire.class)
        public void method(MethodConfig config, Messages messages) {
            var method = config.info();
            String owner = method.declaringClass().name();
            if (method.isConstructor()) {
                if (!owner.equals(CHILD)) throw new AssertionError("inherited constructor");
                messages.info("inherited-child-constructor");
            } else if (method.name().equals("init") && owner.equals(PARENT)) {
                config.addAnnotation(Inject.class);
                config.parameters().get(0).addAnnotation(Special.class);
                messages.info("inherited-private-init");
            } else if (method.name().equals("overridden")) {
                if (owner.equals(PARENT)) messages.info("inherited-parent-override");
                if (owner.equals(CHILD)) messages.info("inherited-child-override");
            }
        }
    }

    @Inject Parent parent;
    @Inject Child child;
    @Inject Sibling sibling;

    public String result() {
        if (child.field != null) throw new AssertionError("hidden field injected");
        return "parent=" + parent.result() + " child=" + child.result() + " sibling=" + sibling.result();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
