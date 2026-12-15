package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Typed;
import jakarta.enterprise.inject.build.compatible.spi.BeanInfo;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.ClassConfig;
import jakarta.enterprise.inject.build.compatible.spi.Enhancement;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.enterprise.inject.build.compatible.spi.Registration;
import jakarta.enterprise.inject.build.compatible.spi.Validation;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiRegistrationProbe extends HttpServlet {
    public interface Service { String value(); }

    @ApplicationScoped @Named("direct")
    public static class Direct implements Service {
        public String value() { return "class"; }
    }

    @Dependent @Typed(Hidden.class)
    public static class Hidden implements Service {
        public String value() { return "hidden"; }
    }

    public static class Product implements Service {
        private final String value;
        Product(String value) { this.value = value; }
        public String value() { return value; }
    }

    @Dependent public static class Factory {
        @Produces @Named("provided") Product field = new Product("field");
        @Produces @Named public Product create() { return new Product("method"); }
    }

    public static class Rejected implements BuildCompatibleExtension {
        @Registration(types = Direct.class)
        public void reject(Messages messages, BeanInfo bean) {
            if (bean.isClassBean()) messages.error("registration-rejected");
        }
    }

    public static class Extension implements BuildCompatibleExtension {
        private boolean enhanced;
        private int classes, fields, methods;
        private BeanInfo factory;

        @Registration(types = Factory.class)
        public void factory(BeanInfo info) {
            if (factory != null || info.name() != null || info.priority() != null
                    || info.isAlternative() || info.isInterceptor())
                throw new AssertionError("unexpected factory metadata");
            factory = info;
        }

        @Enhancement(types = Direct.class)
        public void enhance(ClassConfig config) { enhanced = true; }

        @Registration(types = Service.class)
        public void register(BeanInfo bean, Messages messages) {
            if (!enhanced || bean.isSynthetic()) throw new AssertionError("registration phase");
            if (bean.isClassBean()) {
                if (!bean.declaringClass().name().equals("probe.ServletCdiRegistrationProbe$Direct")
                        || !bean.name().equals("direct")
                        || !bean.scope().isNormal()
                        || !bean.scope().name().equals("jakarta.enterprise.context.ApplicationScoped"))
                    throw new AssertionError("unexpected class bean");
                classes++;
                messages.info("registration-class");
            } else {
                if (!bean.declaringClass().name().equals("probe.ServletCdiRegistrationProbe$Factory")
                        || bean.scope().isNormal()
                        || !bean.scope().name().equals("jakarta.enterprise.context.Dependent"))
                    throw new AssertionError("unexpected producer");
                if (bean.isProducerField() && bean.producerField().name().equals("field")
                        && bean.name().equals("provided")) {
                    fields++;
                    messages.info("registration-field");
                } else if (bean.isProducerMethod() && bean.producerMethod().name().equals("create")
                        && bean.name().equals("create")) {
                    methods++;
                    messages.info("registration-method");
                } else throw new AssertionError("unexpected producer kind");
            }
        }

        @Validation public void validate(Messages messages) {
            if (factory == null || !factory.scope().annotation().name().equals("jakarta.enterprise.context.Dependent"))
                messages.error("missing factory metadata");
            if (classes != 1 || fields != 1 || methods != 1)
                messages.error("unexpected registration count");
            else messages.info("registration-complete");
        }
    }

    @Inject @Named("direct") Service direct;
    @Inject @Named("provided") Service provided;
    @Inject @Named("create") Service created;

    public String result() {
        return direct.value() + "/" + provided.value() + "/" + created.value();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
