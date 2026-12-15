package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.ConversationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.Initialized;
import jakarta.enterprise.context.NormalScope;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.context.SessionScoped;
import jakarta.enterprise.context.control.ActivateRequestContext;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Model;
import jakarta.enterprise.inject.Stereotype;
import jakarta.enterprise.inject.spi.BeanContainer;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.inject.Qualifier;
import jakarta.inject.Scope;
import jakarta.inject.Singleton;
import jakarta.interceptor.InterceptorBinding;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerKindsProbe extends HttpServlet {
    @Scope @Retention(RUNTIME)
    public @interface Local {}

    @NormalScope @Retention(RUNTIME)
    public @interface Shared {}

    @NormalScope(passivating = true) @Retention(RUNTIME)
    public @interface Stored {}

    @Qualifier @Retention(RUNTIME)
    public @interface Special {}

    @Stereotype @RequestScoped @Retention(RUNTIME)
    public @interface Handler {}

    @InterceptorBinding @Retention(RUNTIME)
    public @interface Logged {}

    @Retention(RUNTIME)
    public @interface Plain {}

    @Inject BeanManager manager;
    @Inject BeanContainer container;

    private int flags(BeanContainer api, Class<? extends Annotation> type) {
        return (api.isScope(type) ? 1 : 0)
                | (api.isNormalScope(type) ? 2 : 0)
                | (manager.isPassivatingScope(type) ? 4 : 0)
                | (api.isQualifier(type) ? 8 : 0)
                | (api.isStereotype(type) ? 16 : 0)
                | (api.isInterceptorBinding(type) ? 32 : 0);
    }

    private int kinds(Class<? extends Annotation> type) {
        int result = flags(container, type);
        if (flags(manager, type) != result) throw new AssertionError(type);
        return result;
    }

    public String result() {
        return kinds(Dependent.class) + "/" + kinds(Singleton.class)
                + "/" + kinds(ApplicationScoped.class) + "/" + kinds(RequestScoped.class)
                + "/" + kinds(SessionScoped.class) + "/" + kinds(ConversationScoped.class)
                + " " + kinds(Any.class) + "/" + kinds(Default.class)
                + "/" + kinds(Named.class) + "/" + kinds(Initialized.class)
                + "/" + kinds(Model.class) + "/" + kinds(ActivateRequestContext.class)
                + " " + kinds(Local.class) + "/" + kinds(Shared.class) + "/" + kinds(Stored.class)
                + "/" + kinds(Special.class) + "/" + kinds(Handler.class)
                + "/" + kinds(Logged.class) + "/" + kinds(Plain.class);
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
