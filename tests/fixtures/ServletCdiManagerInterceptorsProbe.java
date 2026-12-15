package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.InterceptionType;
import jakarta.enterprise.inject.spi.Interceptor;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.interceptor.AroundInvoke;
import jakarta.interceptor.InterceptorBinding;
import jakarta.interceptor.InvocationContext;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.Target;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.Map;
import static java.lang.annotation.ElementType.METHOD;
import static java.lang.annotation.ElementType.TYPE;
import static java.lang.annotation.RetentionPolicy.RUNTIME;
import static jakarta.enterprise.inject.spi.InterceptionType.AROUND_INVOKE;

@Dependent
@WebServlet("/")
public class ServletCdiManagerInterceptorsProbe extends HttpServlet {
    @InterceptorBinding @Retention(RUNTIME) @Target({TYPE, METHOD})
    public @interface Trace {
        int value();
        @Nonbinding String label() default "standard";
    }

    @Trace(value = 7, label = "different") public static class Match {}
    @Trace(8) public static class Other {}
    @InterceptorBinding @Retention(RUNTIME) @Target(TYPE) @Trace(7)
    public @interface Composed {}
    @Composed public static class Indirect {}
    private static int created, calls, destroyed, initialized;

    @InterceptorBinding @Retention(RUNTIME) @Target(TYPE)
    public @interface Lifecycle {}

    @jakarta.interceptor.Interceptor @Priority(25) @Lifecycle
    public static class Init {
        @jakarta.annotation.PostConstruct void start(InvocationContext ctx) throws Exception {
            ctx.proceed();
        }
    }

    @jakarta.interceptor.Interceptor @Priority(90) @Trace(7)
    public static class Inner {
        public Inner() { ++created; }
        @AroundInvoke Object around(InvocationContext ctx) throws Exception { return ctx.proceed(); }
    }

    @jakarta.interceptor.Interceptor @Priority(12) @Trace(7)
    public static class Outer {
        public Outer() { ++created; }
        @jakarta.annotation.PostConstruct void init() { ++initialized; }
        @jakarta.annotation.PreDestroy void release() { ++destroyed; }
        @AroundInvoke Object around(InvocationContext ctx) throws Exception {
            ++calls;
            return "outer-" + ctx.proceed();
        }
    }

    @jakarta.interceptor.Interceptor @Trace(7)
    public static class Xml {
        public Xml() { ++created; }
        @AroundInvoke Object around(InvocationContext ctx) throws Exception { return ctx.proceed(); }
    }

    @jakarta.interceptor.Interceptor @Trace(7)
    public static class Disabled {
        @AroundInvoke Object around(InvocationContext ctx) throws Exception { return ctx.proceed(); }
    }

    static class Call implements InvocationContext {
        int proceeded;
        public Object getTarget() { return this; }
        public Object getTimer() { return null; }
        public Method getMethod() { return null; }
        public Constructor<?> getConstructor() { return null; }
        public Object[] getParameters() { return new Object[0]; }
        public void setParameters(Object[] values) {}
        private final Map<String, Object> data = new java.util.HashMap<>();
        public Map<String, Object> getContextData() { return data; }
        public Object proceed() { ++proceeded; return "result"; }
    }

    @Inject BeanManager manager;

    private static void check(Interceptor<?> bean, Class<?> expected) {
        var bindings = bean.getInterceptorBindings();
        if (bean.getBeanClass() != expected || bean.getScope() != Dependent.class
                || !bean.intercepts(AROUND_INVOKE) || bean.intercepts(InterceptionType.POST_CONSTRUCT)
                || !bean.getTypes().contains(expected) || bindings.size() != 1)
            throw new AssertionError("interceptor metadata");
        var trace = (Trace) bindings.iterator().next();
        if (trace.value() != 7 || !trace.label().equals("standard"))
            throw new AssertionError("interceptor binding");
    }

    private <T> void invoke(Interceptor<T> bean) throws Exception {
        var owner = manager.createCreationalContext(bean);
        var instance = bean.create(owner);
        var context = new Call();
        try {
            if (!"outer-result".equals(bean.intercept(AROUND_INVOKE, instance, context))
                    || context.proceeded != 1)
                throw new AssertionError("interception");
        } finally {
            bean.destroy(instance, owner);
        }
    }

    private <T> void initialize(Interceptor<T> bean) throws Exception {
        var owner = manager.createCreationalContext(bean);
        var instance = bean.create(owner);
        var context = new Call();
        try {
            bean.intercept(InterceptionType.POST_CONSTRUCT, instance, context);
            if (context.proceeded != 1) throw new AssertionError("lifecycle callback");
        } finally {
            bean.destroy(instance, owner);
        }
    }

    public String result() throws Exception {
        int before = created;
        var trace = Match.class.getAnnotation(Trace.class);
        var beans = manager.resolveInterceptors(AROUND_INVOKE, trace);
        int indirect = manager.resolveInterceptors(AROUND_INVOKE,
                Indirect.class.getAnnotation(Composed.class)).size();
        if (indirect != 3) throw new AssertionError("composed " + indirect);
        if (beans.size() != 3 || !manager.resolveInterceptors(InterceptionType.POST_CONSTRUCT, trace).isEmpty()
                || !manager.resolveInterceptors(AROUND_INVOKE, Other.class.getAnnotation(Trace.class)).isEmpty())
            throw new AssertionError("interceptor selection");
        check(beans.get(0), Outer.class);
        check(beans.get(1), Inner.class);
        check(beans.get(2), Xml.class);
        try {
            manager.resolveInterceptors(AROUND_INVOKE);
            throw new AssertionError("empty bindings");
        } catch (IllegalArgumentException expected) {}
        try {
            manager.resolveInterceptors(AROUND_INVOKE, Outer.class.getAnnotation(Priority.class));
            throw new AssertionError("nonbinding annotation");
        } catch (IllegalArgumentException expected) {}
        if (manager.resolveInterceptors(AROUND_INVOKE, trace, trace).size() != 3)
            throw new AssertionError("repeated binding");
        var init = manager.resolveInterceptors(InterceptionType.POST_CONSTRUCT,
                Init.class.getAnnotation(Lifecycle.class));
        if (init.size() != 1 || !init.get(0).intercepts(InterceptionType.POST_CONSTRUCT))
            throw new AssertionError("lifecycle selection");
        initialize(init.get(0));
        if (created != before) throw new AssertionError("eager creation");
        invoke(beans.get(0));
        if (created != before + 1 || calls != created || destroyed != 0 || initialized != 0)
            throw new AssertionError("callback count " + before + "/" + created + "/" + calls
                    + "/" + destroyed + "/" + initialized);
        return "ordered bindings lazy validated invoked";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        try {
            res.getWriter().println(result());
        } catch (Exception e) {
            throw new IOException(e);
        }
    }
}
