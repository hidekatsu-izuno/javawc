package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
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
public class ServletCdiInvokeProbe extends HttpServlet {
    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    public @interface Traced {}

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    public @interface Guarded {}

    @Dependent public static class Prefix {
        public String apply(String text) { return "tag-" + text; }
    }

    @Traced @Interceptor @Priority(314)
    public static class Trace {
        @Inject Prefix prefix;
        private int calls;

        @AroundInvoke public Object invoke(InvocationContext ctx) throws Exception {
            if (!(ctx.getTarget() instanceof Service)
                    || ctx.getContextData().put("target", ctx.getTarget()) != null)
                throw new AssertionError("expected fresh context for Service");
            String text = (String) ctx.getParameters()[0];
            ctx.setParameters(new Object[] {prefix.apply(text)});
            return "trace" + (++calls) + "(" + (String) ctx.proceed() + ")";
        }
    }

    @Guarded @Interceptor
    public static class Guard {
        @AroundInvoke public Object invoke(InvocationContext ctx) throws Exception {
            if (ctx.getContextData().get("target") != ctx.getTarget())
                throw new AssertionError("interceptors did not share context");
            if ("tag-deny".equals(ctx.getParameters()[0])) return "denied";
            return "guard(" + (String) ctx.proceed() + ")";
        }
    }

    @Traced @ApplicationScoped public static class Service {
        private int calls;

        @Guarded public String guarded(String text) { return text + (++calls); }
        public String plain(String text) { return text + (++calls); }
    }

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    public @interface Adjust {}

    @Adjust @Interceptor @Priority(315)
    public static class Numeric {
        @AroundInvoke public Object invoke(InvocationContext ctx) throws Exception {
            if (!ctx.getMethod().getName().equals("calculate"))
                throw new AssertionError("unexpected method");
            int value = (Integer) ctx.getParameters()[0];
            try {
                ctx.setParameters(new Object[] {"bad"});
                throw new AssertionError("invalid argument accepted");
            } catch (IllegalArgumentException expected) {
                ctx.setParameters(new Object[] {value + 1});
            }
            try {
                return (Integer) ctx.proceed() + 10;
            } catch (IllegalStateException expected) {
                return -1;
            }
        }
    }

    @Dependent public static class Numbers {
        @Adjust public int calculate(int value) {
            if (value < 0) throw new IllegalStateException();
            return value * 2;
        }
    }

    @Inject Numbers numbers;
    @Inject Service service;

    public String result() {
        if (numbers.calculate(4) != 20 || numbers.calculate(-3) != -1)
            throw new AssertionError("primitive interception failed");
        return service.guarded("ok") + "/" + service.guarded("deny") + "/" + service.plain("free");
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
