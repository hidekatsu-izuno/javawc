package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.inject.Inject;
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
public class ServletCdiLifeInterceptProbe extends HttpServlet {
    private static String trace;

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Traced {}

    @Dependent public static class Label {
        String value() { return "ready"; }
    }

    @Traced @Interceptor @Priority(314)
    public static class Trace {
        private int step;

        private void check(InvocationContext ctx) {
            if (ctx.getMethod() != null || ctx.getConstructor() != null || ctx.getTimer() != null)
                throw new AssertionError("unexpected lifecycle metadata");
            Service target = (Service) ctx.getTarget();
            if (!target.label.value().equals("ready")) throw new AssertionError("missing injection");
            try {
                ctx.getParameters();
                throw new AssertionError("lifecycle parameter access");
            } catch (IllegalStateException expected) {}
            try {
                ctx.setParameters(new Object[0]);
                throw new AssertionError("lifecycle parameter replacement");
            } catch (IllegalStateException expected) {}
        }

        @PostConstruct public void create(InvocationContext ctx) throws Exception {
            check(ctx);
            trace += "create" + (++step) + "(";
            if (ctx.proceed() != null) throw new AssertionError("unexpected construction result");
            trace += ")";
        }

        @AroundInvoke public Object invoke(InvocationContext ctx) throws Exception {
            trace += "call" + (++step) + "(";
            Object result = ctx.proceed();
            trace += ")";
            return result;
        }

        @PreDestroy public void destroy(InvocationContext ctx) throws Exception {
            check(ctx);
            trace += "destroy" + (++step) + "(";
            if (ctx.proceed() != null) throw new AssertionError("unexpected destruction result");
            trace += ")";
        }
    }

    @Dependent @Traced public static class Service {
        @Inject Label label;

        @PostConstruct void init() { trace += label.value(); }
        public void run() { trace += "run"; }
        @PreDestroy void close() { trace += "close"; }
    }

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.TYPE)
    public @interface Managed {}

    @Managed @Interceptor @Priority(315)
    public static class LifecycleOnly {
        private boolean created;

        @PostConstruct void start(InvocationContext ctx) throws Exception {
            created = true;
            trace += "[start";
            ctx.proceed();
        }

        @PreDestroy void stop(InvocationContext ctx) throws Exception {
            if (!created) throw new AssertionError("different lifecycle interceptor");
            ctx.proceed();
            trace += "stop]";
        }
    }

    // No business methods, injection points or callbacks on the target.
    @Dependent @Managed public static class Empty {}

    @Inject Instance<Empty> empty;
    @Inject Instance<Service> services;

    public String result() {
        trace = "";
        Service service = services.get();
        service.run();
        services.destroy(service);
        empty.destroy(empty.get());
        return trace;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
