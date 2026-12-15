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
import java.lang.annotation.Repeatable;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.util.Set;

@Dependent
@WebServlet("/")
public class ServletCdiRepeatableProbe extends HttpServlet {
    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    @Repeatable(Flags.class)
    public @interface Flag {
        int value();
    }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    public @interface Flags {
        Flag[] value();
    }

    // An annotation array alone does not make an annotation a repeatable container.
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.METHOD)
    public @interface Other {
        Flag[] value();
    }

    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE, ElementType.METHOD})
    public @interface Observed {}

    @Observed @Interceptor @Priority(310)
    public static class Recorder {
        @AroundInvoke public Object record(InvocationContext ctx) throws Exception {
            Set<Flag> flags = ctx.getInterceptorBindings(Flag.class);
            int mask = 0;
            for (Flag flag : flags) mask |= flag.value();
            Flag first = ctx.getInterceptorBinding(Flag.class);
            if (first == null || (mask & first.value()) == 0 || ctx.getInterceptorBinding(Flags.class) != null)
                throw new AssertionError("inconsistent binding lookup");
            return mask + ":" + flags.size() + ":" + ctx.getInterceptorBindings().size() + "-" + ctx.proceed();
        }
    }

    @Flag(2) @Flag(1) @Interceptor @Priority(311)
    public static class Both {
        @AroundInvoke public Object wrap(InvocationContext ctx) throws Exception {
            return "both(" + ctx.proceed() + ")";
        }
    }

    @Flag(2) @Interceptor @Priority(312)
    public static class Second {
        @AroundInvoke public Object wrap(InvocationContext ctx) throws Exception {
            return "two(" + ctx.proceed() + ")";
        }
    }

    @Observed @Flag(1) @Flag(4) @ApplicationScoped public static class Service {
        @Observed public String base() { return "a"; }
        @Flag(2) public String single() { return "b"; }
        @Flag(2) @Flag(8) public String repeated() { return "c"; }
        @Flag(1) @Flag(2) public String pair() { return "d"; }
        @Other({@Flag(2), @Flag(1)}) public String unrelated() { return "e"; }
        @Flag(2) @Flag(2) public String duplicate() { return "f"; }
    }

    @Inject Service service;
    public String result() {
        return service.base() + "/" + service.single() + "/" + service.repeated() + "/" + service.pair()
                + "/" + service.unrelated() + "/" + service.duplicate();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
