package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.inject.Inject;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.inject.Provider;
import jakarta.inject.Qualifier;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.io.IOException;

@Dependent
@WebServlet("/*")
public class ServletValidationProbe extends HttpServlet {
    public static class Form {
        @NotNull(message="missing") String title;
    }
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Selected {}
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Unavailable {}

    @Dependent
    public static class Products {
        static int calls;
        @Selected @Produces Validator custom(ValidatorFactory factory) {
            calls++;
            return factory.getValidator();
        }
    }
    @Dependent
    public static class Service {
        final ValidatorFactory factory;
        final Validator validator;
        @Inject public Service(ValidatorFactory factory, Validator validator) {
            this.factory = factory;
            this.validator = validator;
        }
    }

    @Inject BeanManager manager;
    @Inject Validator validator;
    @Inject @Any Instance<Validator> all;
    @Inject @Selected Instance<Validator> selected;
    @Inject ValidatorFactory factory;
    @Inject Service service;
    @Inject Provider<Validator> provider;
    @Inject Instance<ValidatorFactory> factories;
    @Inject @Selected Validator custom;
    @Inject @Unavailable Instance<Validator> unavailable;
    Validator initialized;
    @Inject void initValidator(Validator value) { initialized = value; }

    private String lookup(Class<?> type, Object injected) {
        var candidates = manager.getBeans(type);
        var bean = manager.resolve(candidates);
        if (bean == null) return "missing";
        var ctx = manager.createCreationalContext(bean);
        try {
            return type.getSimpleName()+":"+candidates.size()+":"
                +manager.getBeans(type, Any.Literal.INSTANCE).size()+":"
                +(bean.getScope()==ApplicationScoped.class)+":"
                +bean.getTypes().contains(type)+":"
                +(manager.getReference(bean,type,ctx)==injected)+":"
                +(manager.createInstance().select(type).get()==injected)+":"
                +manager.createInstance().select(type,Any.Literal.INSTANCE).isAmbiguous()+":"
                +manager.createInstance().select(type).select(Any.Literal.INSTANCE).isAmbiguous()+":"
                +manager.createInstance().select(type).select(jakarta.enterprise.inject.Default.Literal.INSTANCE).isResolvable();
        } finally {
            ctx.release();
        }
    }

    public String check() {
        Form form = new Form();
        String message = validator.validate(form).iterator().next().getMessage();
        form.title = "ready";
        return message+"/"+factory.getValidator().validate(form).size()
            +"/"+(validator == initialized)+"/"+(validator == service.validator)
            +"/"+(factory == service.factory)+"/"+(provider.get() == validator)
            +"/"+factories.isResolvable()+"/"+(factories.get() == factory)
            +"/"+custom.validate(form).size()+"/"+Products.calls+"/"+unavailable.isUnsatisfied()
            +"/"+all.select(Validator.class).isAmbiguous()+"/"+selected.select(Validator.class).isResolvable()
            +"/"+lookup(Validator.class, validator)+"/"+lookup(ValidatorFactory.class, factory);
    }
    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.getWriter().println(check());
    }
}
