package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.*;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;
import java.lang.reflect.ParameterizedType;
import java.lang.annotation.*;

@Dependent
@WebServlet("/")
public class ServletCdiMetadataProbe extends HttpServlet {
    static int created;
    public interface Base<T> {}
    public interface Service extends Base<String> {}
    @Stereotype @Dependent @Retention(RetentionPolicy.RUNTIME)
    public @interface Component {}
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Region {
        int value();
        @Nonbinding String label() default "";
    }

    @Component @Named @Alternative @Priority(100) @Typed(Service.class)
    public static class Primary implements Service {
        public Primary() { created++; }
    }
    @Dependent public static class Other implements Service {
        public Other() { created++; }
    }
    public static class Report {}
    @Dependent public static class Maker {
        @Produces @Named Report getReport() {
            created++;
            return new Report();
        }
        @Produces @Named("regional") @Region(value=7, label="east")
        Service getService() {
            return new Other();
        }
    }

    @Inject @Named("primary") Instance<Service> primary;
    @Inject @Named("report") Instance<Report> reports;
    @Inject Instance<Other> other;
    @Inject @Region(7) Instance<Service> regional;

    private String describe(Bean<?> bean) {
        String region = "-";
        boolean any = false, def = false;
        String named = "-";
        for (Annotation a : bean.getQualifiers()) {
            if (a instanceof Any) any = true;
            if (a instanceof Default) def = true;
            if (a instanceof Named n) named = n.value();
            if (a instanceof Region r) region = r.value() + r.label();
        }
        var types = bean.getTypes();
        try {
            types.clear();
            throw new AssertionError("mutable types");
        } catch (UnsupportedOperationException expected) {}
        boolean generic = false;
        for (var type : types) {
            if (type instanceof ParameterizedType p && p.getRawType() == Base.class
                    && p.getActualTypeArguments()[0] == String.class) generic = true;
        }
        return bean.getName() + "/" + bean.isAlternative() + "/"
                + (bean.getScope() == Dependent.class) + "/" + (bean.getBeanClass() == Maker.class)
                + "/" + types.size() + types.contains(Object.class) + types.contains(Service.class)
                + types.contains(Base.class) + generic + types.contains(Other.class)
                + "/" + bean.getStereotypes().contains(Component.class)
                + "/" + any + def + named + region;
    }

    public String result() {
        return describe(primary.getHandle().getBean()) + " " + describe(other.getHandle().getBean())
                + " " + describe(regional.getHandle().getBean())
                + " " + reports.getHandle().getBean().getName() + " created=" + created;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
