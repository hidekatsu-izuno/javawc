package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.context.control.ActivateRequestContext;
import jakarta.enterprise.inject.Model;
import jakarta.enterprise.inject.Stereotype;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.interceptor.InterceptorBinding;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Annotation;
import java.lang.annotation.Documented;
import java.lang.annotation.Retention;
import java.lang.annotation.Target;
import java.util.Set;
import static java.lang.annotation.ElementType.TYPE;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerDefinitionsProbe extends HttpServlet {
    @InterceptorBinding @Retention(RUNTIME) @Target(TYPE)
    public @interface Logged { int level() default 1; }

    @InterceptorBinding @Logged(level = 7) @Retention(RUNTIME) @Target(TYPE)
    public @interface Trace {}

    @Stereotype @RequestScoped @Retention(RUNTIME) @Target(TYPE)
    public @interface Handler {}

    @Stereotype @Handler @Logged(level = 3) @Retention(RUNTIME) @Target(TYPE)
    public @interface Service {}

    @Inject BeanManager manager;

    private Annotation require(Set<Annotation> definition, Class<? extends Annotation> type) {
        for (Annotation annotation : definition)
            if (annotation.annotationType() == type) return annotation;
        throw new AssertionError(type);
    }

    private void check(Set<Annotation> definition, Class<? extends Annotation> role, int size) {
        if (definition.size() != size) throw new AssertionError("definition size");
        require(definition, role);
        require(definition, Retention.class);
        require(definition, Target.class);
    }

    public String result() {
        Set<Annotation> service = manager.getStereotypeDefinition(Service.class);
        check(service, Stereotype.class, 5);
        // Handler is present directly. Its own RequestScoped is not expanded here.
        require(service, Handler.class);
        if (((Logged) require(service, Logged.class)).level() != 3)
            throw new AssertionError("stereotype member");
        Set<Annotation> handler = manager.getStereotypeDefinition(Handler.class);
        check(handler, Stereotype.class, 4);
        require(handler, RequestScoped.class);

        Set<Annotation> trace = manager.getInterceptorBindingDefinition(Trace.class);
        check(trace, InterceptorBinding.class, 4);
        if (((Logged) require(trace, Logged.class)).level() != 7)
            throw new AssertionError("binding member");

        Set<Annotation> model = manager.getStereotypeDefinition(Model.class);
        check(model, Stereotype.class, 6);
        require(model, RequestScoped.class);
        require(model, Documented.class);
        if (!((Named) require(model, Named.class)).value().isEmpty())
            throw new AssertionError("model name");
        Set<Annotation> activate = manager.getInterceptorBindingDefinition(ActivateRequestContext.class);
        check(activate, InterceptorBinding.class, 4);
        require(activate, Documented.class);

        try {
            manager.getStereotypeDefinition(Trace.class);
            throw new AssertionError("binding accepted as stereotype");
        } catch (IllegalArgumentException expected) {}
        try {
            manager.getInterceptorBindingDefinition(Service.class);
            throw new AssertionError("stereotype accepted as binding");
        } catch (IllegalArgumentException expected) {}
        return "stereotypes bindings members rejected";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
