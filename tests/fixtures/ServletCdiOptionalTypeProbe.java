package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.List;

@Dependent
@WebServlet("/")
public class ServletCdiOptionalTypeProbe extends HttpServlet {
    public static class OptionalDependency {}
    public static class GenericField { public List<OptionalDependency> values; }
    public static class ErasedField { public OptionalDependency value; }
    public static class Present { public String name; }

    @Inject BeanManager manager;

    private String inspect(Class<?> type) {
        try {
            return manager.createAnnotatedType(type).getJavaClass().getSimpleName();
        } catch (Throwable failure) {
            // Weld adds a provider-specific wrapper around the Java linkage error.
            if ("org.jboss.weld.resources.spi.ResourceLoadingException".equals(failure.getClass().getName())) {
                failure = failure.getCause();
            }
            String result = failure.getClass().getName();
            if (failure.getCause() != null) result += "/" + failure.getCause();
            return result;
        }
    }

    public String result() {
        return inspect(Present.class) + " " + inspect(GenericField.class)
                + " " + inspect(ErasedField.class) + " " + inspect(Present.class);
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
