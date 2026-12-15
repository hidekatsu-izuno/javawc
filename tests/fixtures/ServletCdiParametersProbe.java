package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.Enhancement;
import jakarta.enterprise.inject.build.compatible.spi.MethodConfig;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiParametersProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME) public @interface Left {}
    @Qualifier @Retention(RetentionPolicy.RUNTIME) public @interface Right {}

    public interface Item { String value(); }
    @Dependent @Left public static class A implements Item {
        public String value() { return "A"; }
    }
    @Dependent @Right public static class B implements Item {
        public String value() { return "B"; }
    }
    @Dependent public static class DefaultItem implements Item {
        public String value() { return "D"; }
    }

    @Dependent public static class Pair {
        String constructed, initialized, single;

        @Inject public Pair(Item first, Item second) {
            constructed = first.value() + second.value();
        }
        @Inject void init(Item first, Item second) {
            initialized = first.value() + second.value();
        }
        @Inject void init(Item single) {
            this.single = single.value();
        }
    }

    // The test compiles this class without MethodParameters.
    @Dependent public static class Unnamed {
        String values;
        @Inject void init(Item first, Item second) {
            values = first.value() + second.value();
        }
    }

    public static class Extension implements BuildCompatibleExtension {
        @Enhancement(types = {Pair.class, Unnamed.class})
        public void enhance(MethodConfig config) {
            var method = config.info();
            var parameters = config.parameters();
            if (parameters.size() != method.parameters().size())
                throw new AssertionError("parameter count");
            if (parameters.size() < 2) return;

            var first = parameters.get(0);
            var second = parameters.get(1);
            boolean unnamed = first.info().name().equals("arg0");
            if (!(unnamed ? second.info().name().equals("arg1")
                    : first.info().name().equals("first") && second.info().name().equals("second")))
                throw new AssertionError("parameter names");
            if (!method.parameters().get(0).name().equals(first.info().name())
                    || !method.parameters().get(1).name().equals(second.info().name())
                    || !first.info().declaringMethod().name().equals(method.name())
                    || second.info().declaringMethod().isConstructor() != method.isConstructor())
                throw new AssertionError("parameter metadata");

            if (unnamed) {
                second.addAnnotation(Right.class);
            } else if (method.isConstructor()) {
                first.addAnnotation(Left.class);
                second.addAnnotation(Right.class);
            } else {
                first.addAnnotation(Right.class);
                second.addAnnotation(Left.class);
            }
        }
    }

    @Inject Pair pair;
    @Inject Unnamed unnamed;

    public String result() {
        return "ctor=" + pair.constructed + " init=" + pair.initialized
                + " single=" + pair.single + " unnamed=" + unnamed.values;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
