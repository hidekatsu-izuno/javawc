package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.ClassConfig;
import jakarta.enterprise.inject.build.compatible.spi.Discovery;
import jakarta.enterprise.inject.build.compatible.spi.Enhancement;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.enterprise.inject.build.compatible.spi.Validation;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiValidationProbe extends HttpServlet {
    @Dependent public static class Service {
        public String result() { return "validation-ok"; }
    }

    public static class Lifecycle implements BuildCompatibleExtension {
        private int state;

        @Priority(3000) @Validation
        public void finish(Messages messages) {
            if (state != 4) throw new AssertionError("validation order");
            messages.warn("validation-finish");
        }

        @Validation
        public void middle(Messages messages) {
            if (state != 3) throw new AssertionError("default validation priority");
            state = 4;
            messages.info("validation-middle");
        }

        @Priority(10) @Validation
        public void start() {
            if (state != 2) throw new AssertionError("validation lost extension state");
            state = 3;
        }

        @Enhancement(types = Service.class)
        public void enhance(ClassConfig config) {
            if (state != 1) throw new AssertionError("enhancement lost extension state");
            state = 2;
        }

        @Discovery public void discover() { state = 1; }
    }

    public static class ValidationOnly implements BuildCompatibleExtension {
        @Validation public void validate(Messages messages) {
            messages.info("validation-only");
        }
    }

    public static class Rejected implements BuildCompatibleExtension {
        @Validation @Priority(100) public void first(Messages messages) {
            messages.error("validation-first-error");
            messages.error(new Exception("validation-exception"));
        }
        @Validation @Priority(200) public void second(Messages messages) {
            messages.error("validation-second-error");
        }
    }

    public static class DiscoveryError implements BuildCompatibleExtension {
        @Discovery public void discover(Messages messages) {
            messages.error("validation-discovery-error");
        }
        @Validation public void validate(Messages messages) {
            messages.info("validation-after-discovery-error");
        }
    }

    @Inject Service service;
    public String result() { return service.result(); }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
