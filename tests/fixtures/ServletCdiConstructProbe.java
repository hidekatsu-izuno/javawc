package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.Priority;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.CreationException;
import jakarta.inject.Inject;
import jakarta.interceptor.AroundConstruct;
import jakarta.interceptor.AroundInvoke;
import jakarta.interceptor.Interceptor;
import jakarta.interceptor.InterceptorBinding;
import jakarta.interceptor.InvocationContext;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

@Dependent
@WebServlet("/")
public class ServletCdiConstructProbe extends HttpServlet {
    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Traced {}

    @Dependent public static class Helper {
        final String name;
        public Helper() { this("original"); }
        Helper(String name) { this.name = name; }
    }

    @Traced @Interceptor @Priority(312)
    public static class Trace {
        private int step;
        private Object built;

        @AroundConstruct public void construct(InvocationContext ctx) throws Exception {
            if (ctx.getTarget() != null || ctx.getMethod() != null || ctx.getTimer() != null)
                throw new AssertionError("unexpected initial context");
            if (ctx.getConstructor().getDeclaringClass() != Service.class
                    || ctx.getConstructor().getParameterCount() != 1
                    || ctx.getConstructor().getParameterTypes()[0] != Helper.class)
                throw new AssertionError("incorrect constructor");
            if (!((Helper) ctx.getParameters()[0]).name.equals("original"))
                throw new AssertionError("constructor injection");
            ctx.setParameters(new Object[] {new Helper("changed" + (++step))});
            if (ctx.proceed() != null) throw new AssertionError("constructor result");
            Service service = (Service) ctx.getTarget();
            if (!service.text.equals("changed1") || service.field != null)
                throw new AssertionError("constructor order");
            built = service;
        }

        @PostConstruct public void init(InvocationContext ctx) throws Exception {
            if (ctx.getTarget() != built || ((Service) built).field == null)
                throw new AssertionError("post construction order");
            ((Service) built).text += "-init" + (++step);
            ctx.proceed();
        }

        @AroundInvoke public Object call(InvocationContext ctx) throws Exception {
            if (ctx.getTarget() != built) throw new AssertionError("wrong target");
            return ctx.proceed() + "-call" + (++step);
        }
    }

    @Traced @Dependent public static class Service {
        @Inject Helper field;
        String text;
        @Inject public Service(Helper argument) { text = argument.name; }
        @PostConstruct void initialized() { text += "-" + field.name; }
        public String read() { return text; }
    }

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Skip {}

    @Skip @Interceptor @Priority(313)
    public static class Skipper {
        @AroundConstruct public void skip(InvocationContext ctx) {
            if (ctx.getTarget() != null) throw new AssertionError("premature target");
        }
    }

    @Skip @ApplicationScoped public static class Rejected {
        public void run() { throw new AssertionError("constructed despite skipped proceed"); }
    }

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.CONSTRUCTOR})
    public @interface Selected {
        int value() default 1;
    }

    @Selected(2) @Interceptor @Priority(314)
    public static class ConstructorOnly {
        @AroundConstruct public Object call(InvocationContext ctx) throws Exception {
            if (ctx.getInterceptorBinding(Selected.class).value() != 2)
                throw new AssertionError("constructor binding");
            Object result = ctx.proceed();
            ((Local) ctx.getTarget()).intercepted = true;
            return result;
        }
    }

    @Selected @Dependent public static class Local {
        boolean intercepted;
        @Selected(2) public Local() {}
    }

    @Inject Local local;
    @Inject Rejected rejected;
    @Inject Service service;
    public String result() {
        if (!local.intercepted) throw new AssertionError("missing constructor override");
        try {
            rejected.run();
            throw new AssertionError("missing creation failure");
        } catch (CreationException expected) {
            return service.read();
        }
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
