package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.enterprise.inject.spi.InjectionPoint;
import jakarta.enterprise.inject.spi.ProcessInjectionPoint;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionPointConfigProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Original {}

    public interface Service {}
    @Dependent @Original public static class First implements Service {}
    @Dependent public static class Second implements Service {}

    @Dependent public static class Owner {
        @Inject @Original Service field;
    }

    public static class Registered implements Extension {
        InjectionPoint original;
        int stages;
        int requests;

        void first(@Observes @Priority(10) ProcessInjectionPoint<Owner, Service> event) {
            original = event.getInjectionPoint();
            if (stages != 0 || !original.getAnnotated().isAnnotationPresent(Original.class))
                throw new AssertionError("original metadata");
            event.setInjectionPoint(original);
            try {
                event.configureInjectionPoint();
                throw new AssertionError("set followed by configuration");
            } catch (IllegalStateException expected) {}
            stages++;
        }

        void configure(@Observes @Priority(20) ProcessInjectionPoint<Owner, Service> event) {
            var config = event.configureInjectionPoint();
            if (stages != 1 || config != event.configureInjectionPoint()
                    || config.type(Second.class).delegate(true).transientField(true)
                            .qualifiers(Default.Literal.INSTANCE).addQualifier(Any.Literal.INSTANCE) != config
                    || event.getInjectionPoint() != original)
                throw new AssertionError("configuration identity");
            try {
                event.setInjectionPoint(original);
                throw new AssertionError("configuration followed by set");
            } catch (IllegalStateException expected) {}
            stages++;
        }

        void update(@Observes @Priority(30) ProcessInjectionPoint<Owner, Service> event) {
            var point = event.getInjectionPoint();
            if (stages != 2 || point == original || point.getType() != Second.class
                    || !point.isDelegate() || !point.isTransient()
                    || point.getQualifiers().size() != 1 || !point.getQualifiers().contains(Any.Literal.INSTANCE)
                    || point.getBean() != original.getBean() || point.getMember() != original.getMember()
                    || point.getAnnotated() != original.getAnnotated())
                throw new AssertionError("updated metadata");
            event.configureInjectionPoint().delegate(false).qualifiers(Set.of(Default.Literal.INSTANCE))
                    .addQualifiers(Any.Literal.INSTANCE).addQualifiers(Set.of(Any.Literal.INSTANCE));
            stages++;
        }
    }

    @Inject BeanManager manager;
    @Inject Owner owner;
    @Inject @Original Service unchanged;

    public String result() {
        Registered ext = manager.getExtension(Registered.class);
        if (ext.stages != 3 || !(unchanged instanceof First) || !(owner.field instanceof Second))
            throw new AssertionError("injected dependencies");
        var bean = manager.resolve(manager.getBeans(Owner.class));
        var point = bean.getInjectionPoints().iterator().next();
        if (point.getType() != Second.class || point.isDelegate() || !point.isTransient()
                || point.getBean() != bean || !point.getAnnotated().isAnnotationPresent(Original.class)
                || point.getQualifiers().size() != 1 || !point.getQualifiers().contains(Any.Literal.INSTANCE))
            throw new AssertionError("registered metadata");
        return "extension point configuration " + ++ext.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
