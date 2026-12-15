package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.InterceptionType;
import jakarta.enterprise.inject.spi.Interceptor;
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
import java.util.HashMap;
import java.util.Map;
import static java.lang.annotation.ElementType.TYPE;
import static java.lang.annotation.RetentionPolicy.RUNTIME;
import static jakarta.enterprise.inject.spi.InterceptionType.AROUND_INVOKE;
import static jakarta.enterprise.inject.spi.InterceptionType.POST_CONSTRUCT;

@Dependent
@WebServlet("/")
public class ServletCdiInterceptorChainProbe extends HttpServlet {
    @InterceptorBinding @Retention(RUNTIME) @Target(TYPE)
    public @interface Trace {}

    static class Call implements InvocationContext {
        final Map<String,Object> data = new HashMap<>();
        final IllegalStateException failure = new IllegalStateException("target");
        final int mode;
        String trace = "";
        Object[] params = {"input"};
        int count;

        Call(int mode) { this.mode = mode; }
        public Object getTarget() { return this; }
        public Object getTimer() { return this; }
        public Method getMethod() { return null; }
        public Constructor<?> getConstructor() { return null; }
        public Object[] getParameters() { return params; }
        public void setParameters(Object[] values) { params = values; }
        public Map<String,Object> getContextData() { return data; }
        public Object proceed() {
            trace += "T";
            if (++count == 1 && mode == 3) throw failure;
            return "target" + count;
        }
    }

    public static class Parent {
        @AroundInvoke Object parent(InvocationContext ctx) throws Exception {
            Call call = (Call) ctx.getTarget();
            call.trace += "P";
            if (ctx.getContextData() != call.data || ctx.getTimer() != call
                    || !"input".equals(ctx.getParameters()[0]))
                throw new AssertionError("context forwarding");
            ctx.setParameters(new Object[]{"changed"});
            ctx.getContextData().put("parent", this);
            ctx.getContextData().put("wrapper", ctx);
            if (call.mode == 1) return "stop";
            Object result;
            try {
                result = ctx.proceed();
            } catch (IllegalStateException expected) {
                if (expected != call.failure) throw expected;
                call.trace += "R";
                result = ctx.proceed();
            }
            if (call.mode == 2) result = result + "/" + ctx.proceed();
            call.trace += "p";
            return "parent-" + result;
        }
        @PostConstruct void before(InvocationContext ctx) throws Exception {
            Call call = (Call) ctx.getTarget();
            call.trace += "A";
            ctx.proceed();
            call.trace += "a";
        }
    }

    @jakarta.interceptor.Interceptor @Priority(12) @Trace
    public static class Child extends Parent {
        @AroundInvoke Object child(InvocationContext ctx) throws Exception {
            Call call = (Call) ctx.getTarget();
            if (ctx.getContextData().get("parent") != this
                    || ctx.getContextData().get("wrapper") != ctx
                    || !"changed".equals(ctx.getParameters()[0]))
                throw new AssertionError("lost state");
            call.trace += "C";
            Object result = ctx.proceed();
            call.trace += "c";
            return "child-" + result;
        }
        @PostConstruct void after(InvocationContext ctx) throws Exception {
            Call call = (Call) ctx.getTarget();
            call.trace += "B";
            ctx.proceed();
            call.trace += "b";
        }
    }

    @Inject BeanManager manager;

    private <T> void check(Interceptor<T> bean, InterceptionType type, int mode,
                           String order, String value) throws Exception {
        var owner = manager.createCreationalContext(bean);
        var instance = bean.create(owner);
        var call = new Call(mode);
        try {
            Object result = bean.intercept(type, instance, call);
            if (!order.equals(call.trace) || !(value == null ? result == null : value.equals(result)))
                throw new AssertionError(call.trace + " result=" + result);
        } finally {
            bean.destroy(instance, owner);
        }
    }

    public String result() throws Exception {
        var trace = Child.class.getAnnotation(Trace.class);
        var around = manager.resolveInterceptors(AROUND_INVOKE, trace).get(0);
        check(around, AROUND_INVOKE, 0, "PCTcp", "parent-child-target1");
        check(around, AROUND_INVOKE, 1, "P", "stop");
        check(around, AROUND_INVOKE, 2, "PCTcCTcp", "parent-child-target1/child-target2");
        check(around, AROUND_INVOKE, 3, "PCTRCTcp", "parent-child-target2");
        var init = manager.resolveInterceptors(POST_CONSTRUCT, trace).get(0);
        check(init, POST_CONSTRUCT, 0, "ABTba", null);
        check(init, InterceptionType.PRE_DESTROY, 0, "T", "target1");
        return "ordered forwarded stopped repeated retried lifecycle";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        try {
            res.getWriter().println(result());
        } catch (Exception e) {
            throw new IOException(e);
        }
    }
}
