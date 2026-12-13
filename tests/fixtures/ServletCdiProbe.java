package probe;

import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Vetoed;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@WebServlet("/*")
public class ServletCdiProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Region {
        String value();
        @Nonbinding String note() default "";
    }

    public interface Service { String id(); }
    public interface Special { String id(); }

    public static class Plain implements Service {
        public String id() { return "plain"; }
    }

    @Region(value = "east", note = "implementation")
    public static class East implements Service, Special {
        public String id() { return "east"; }
    }

    @Region("west")
    public static class West implements Service {
        public String id() { return "west"; }
    }

    @Vetoed
    public static class Hidden implements Service {
        public String id() { return "hidden"; }
    }

    @Inject Service implicit;
    @Inject @Default Provider<Service> explicit;
    @Inject @Region(value = "east", note = "caller") Service east;
    @Inject @Any Provider<Special> any;
    @Inject @Region("west") Provider<Service> west;

    public String result() {
        return implicit.id() + "/" + explicit.get().id() + "/" + east.id() + "/"
                + any.get().id() + "/" + west.get().id() + "/"
                + Default.class.isAnnotationPresent(Qualifier.class) + "/"
                + Any.class.isAnnotationPresent(Qualifier.class) + "/"
                + Hidden.class.isAnnotationPresent(Vetoed.class);
    }

    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        response.getWriter().println(result());
    }
}
