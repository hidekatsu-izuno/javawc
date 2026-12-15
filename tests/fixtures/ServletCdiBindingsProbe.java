package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.util.Nonbinding;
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
import java.lang.annotation.Annotation;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiBindingsProbe extends HttpServlet {
    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    public @interface Trace {
        boolean enabled() default true;
        @Nonbinding String value() default "default";
        @Nonbinding int level() default 7;
    }

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    public @interface Audited {}

    // Verify the interface defaults on contexts supplied by an application.
    public static class EmptyContext implements InvocationContext {
        public Object getTarget() { return null; }
        public Object getTimer() { return null; }
        public java.lang.reflect.Method getMethod() { return null; }
        public java.lang.reflect.Constructor<?> getConstructor() { return null; }
        public Object[] getParameters() { return new Object[0]; }
        public void setParameters(Object[] args) {}
        public java.util.Map<String, Object> getContextData() { return null; }
        public Object proceed() { return null; }
    }

    public static class CustomContext extends EmptyContext {
        private final Set<Annotation> annotations;
        CustomContext(Set<Annotation> annotations) { this.annotations = annotations; }
        @Override public Set<Annotation> getInterceptorBindings() { return annotations; }
    }

    @Trace("interceptor") @Interceptor @Priority(321)
    public static class Recorder {
        private static void immutable(Set<?> bindings) {
            try {
                bindings.clear();
                throw new AssertionError("mutable bindings");
            } catch (UnsupportedOperationException expected) {}
        }

        @AroundInvoke public Object record(InvocationContext ctx) throws Exception {
            Trace trace = ctx.getInterceptorBinding(Trace.class);
            Set<Trace> traces = ctx.getInterceptorBindings(Trace.class);
            var all = ctx.getInterceptorBindings();
            if (trace == null || !trace.enabled() || trace.annotationType() != Trace.class || traces.size() != 1
                    || !traces.iterator().next().value().equals(trace.value()))
                throw new AssertionError("inconsistent Trace lookup");
            Audited audited = ctx.getInterceptorBinding(Audited.class);
            if (audited == null) {
                if (!ctx.getInterceptorBindings(Audited.class).isEmpty() || all.size() != 1)
                    throw new AssertionError("unexpected extra binding");
            } else if (ctx.getInterceptorBindings(Audited.class).size() != 1 || all.size() != 2)
                throw new AssertionError("missing extra binding");
            InvocationContext custom = new CustomContext(all);
            if (custom.getInterceptorBinding(Trace.class) != trace
                    || custom.getInterceptorBindings(Trace.class).size() != 1)
                throw new AssertionError("context defaults ignored override");
            immutable(traces);
            immutable(all);
            return trace.value() + ":" + trace.level() + ":" + all.size() + "-" + ctx.proceed();
        }
    }

    @Trace("base") @ApplicationScoped public static class Service {
        public String base() { return "a"; }
        @Trace(value = "override", level = 11) @Audited
        public String override() { return "b"; }
        @Trace(enabled = false) public String unmatched() { return "skipped"; }
        @Trace public String defaults() { return "c"; }
    }

    @Inject Service service;
    public String result() {
        InvocationContext empty = new EmptyContext();
        if (!empty.getInterceptorBindings().isEmpty() || empty.getInterceptorBinding(Trace.class) != null
                || !empty.getInterceptorBindings(Trace.class).isEmpty())
            throw new AssertionError("unexpected default bindings");
        if (!service.unmatched().equals("skipped"))
            throw new AssertionError("binding member mismatch did not exclude interceptor");
        return service.base() + "/" + service.override() + "/" + service.defaults();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
