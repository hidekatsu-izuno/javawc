package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.AfterDeploymentValidation;
import jakarta.enterprise.inject.spi.AfterTypeDiscovery;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.BeforeBeanDiscovery;
import jakarta.enterprise.inject.spi.BeforeShutdown;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionPhasesProbe extends HttpServlet {
    public static class Base implements Extension {
        int stage;

        void advance(Object event, int next) {
            if (event == null || stage + 1 != next)
                throw new AssertionError("phase " + stage + " to " + next);
            stage = next;
        }

        protected void types(@Observes AfterTypeDiscovery event) {
            advance(event, 2);
        }
    }

    public static class Registered extends Base {
        int requests;
        AfterDeploymentValidation validation;

        private void before(@Observes BeforeBeanDiscovery event) {
            advance(event, 1);
        }

        // Declare the later observer first to distinguish priority from declaration order.
        void later(@Observes @Priority(200) AfterBeanDiscovery event) {
            advance(event, 4);
        }

        void earlier(@Observes @Priority(100) AfterBeanDiscovery event) {
            advance(event, 3);
        }

        void ready(BeanManager manager, @Observes AfterDeploymentValidation event) {
            if (manager.getExtension(Registered.class) != this)
                throw new AssertionError("extension identity");
            validation = event;
            advance(event, 5);
        }

        void shutdown(@Observes BeforeShutdown event) {
            advance(event, 6);
            if (requests == 2) System.out.println("extension shutdown");
        }
    }

    @Inject BeanManager manager;

    public String result() {
        Registered extension = manager.getExtension(Registered.class);
        try {
            extension.validation.addDeploymentProblem(new IllegalArgumentException("late"));
            throw new AssertionError("event still active");
        } catch (IllegalStateException expected) {
            // The notification ended before the request began.
        }
        if (extension.stage != 5) throw new AssertionError("incomplete startup");
        return "extension phases " + ++extension.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
