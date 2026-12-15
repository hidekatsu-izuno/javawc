package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.build.compatible.spi.BeanInfo;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.InterceptorInfo;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.enterprise.inject.build.compatible.spi.Registration;
import jakarta.enterprise.inject.build.compatible.spi.Validation;
import jakarta.enterprise.inject.spi.InterceptionType;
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
public class ServletCdiInterceptorsProbe extends HttpServlet {
    @InterceptorBinding
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.METHOD, ElementType.TYPE})
    public @interface Traced {}

    public interface Marker {}

    @Traced @Interceptor @Priority(314)
    public static class Trace implements Marker {
        @AroundInvoke public Object invoke(InvocationContext ctx) throws Exception {
            return ctx.proceed();
        }
    }

    @Traced @Interceptor
    public static class Disabled implements Marker {
        @AroundInvoke public Object invoke(InvocationContext ctx) throws Exception {
            return ctx.proceed();
        }
    }

    @Traced @Interceptor
    public static class XmlEnabled {
        @AroundInvoke public Object execute(InvocationContext ctx) throws Exception {
            return ctx.proceed();
        }
    }

    @Dependent public static class Label implements Marker {
        String text() { return "received"; }
    }

    public static class Extension implements BuildCompatibleExtension {
        private int direct, bean, xml;

        @Registration(types = XmlEnabled.class)
        public void xml(InterceptorInfo info, Messages messages) {
            if (info.priority() != null || !info.intercepts(InterceptionType.AROUND_INVOKE))
                throw new AssertionError("unexpected XML interceptor metadata");
            xml++;
            messages.info("interceptor-xml");
        }
        private InterceptorInfo saved;

        @Registration(types = Marker.class)
        public void register(InterceptorInfo info, Messages messages) {
            if (!info.isInterceptor() || !info.isClassBean() || info.isSynthetic()
                    || !info.declaringClass().name().equals("probe.ServletCdiInterceptorsProbe$Trace")
                    || !info.scope().name().equals("jakarta.enterprise.context.Dependent")
                    || info.priority() != 314 || info.interceptorBindings().size() != 1
                    || !info.interceptorBindings().iterator().next().name()
                            .equals("probe.ServletCdiInterceptorsProbe$Traced"))
                throw new AssertionError("unexpected interceptor metadata");
            saved = info;
            direct++;
            messages.info("interceptor-direct");
        }

        @Registration(types = Trace.class)
        public void registerBean(BeanInfo info, Messages messages) {
            if (!info.isInterceptor() || !info.asInterceptor().intercepts(InterceptionType.AROUND_INVOKE)
                    || info.asInterceptor().intercepts(InterceptionType.AROUND_CONSTRUCT)
                    || info.asInterceptor().intercepts(InterceptionType.POST_CONSTRUCT))
                throw new AssertionError("unexpected interception types");
            bean++;
            messages.info("interceptor-bean");
        }

        @Validation public void validate(Messages messages) {
            if (xml != 1 || direct != 1 || bean != 1 || !saved.intercepts(InterceptionType.AROUND_INVOKE))
                messages.error("unexpected interceptor registration");
            else messages.info("interceptor-checked");
        }
    }

    @Inject Label label;

    public String result() {
        return label.text();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
