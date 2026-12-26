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
import jakarta.enterprise.inject.spi.ProcessAnnotatedType;
import jakarta.enterprise.inject.spi.ProcessSyntheticAnnotatedType;
import jakarta.enterprise.inject.spi.WithAnnotations;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionPhasesProbe extends HttpServlet {
    public static class Parent {}
    @Dependent public static class Marker extends Parent {}
    public static class Extra {}

    public static class Base implements Extension {
        int stage;

        void advance(Object event, int next) {
            if (event == null || stage + 1 != next)
                throw new AssertionError("phase " + stage + " to " + next);
            stage = next;
        }

        protected void types(@Observes AfterTypeDiscovery event, BeanManager manager) {
            event.addAnnotatedType(manager.createAnnotatedType(Extra.class), "late");
            advance(event, 2);
        }
    }

    public static class Registered extends Base {
        int requests;
        int markers;
        int synthetic;
        int extra;
        int family;
        int marked;

        void annotated(@Observes @WithAnnotations(Dependent.class) ProcessAnnotatedType<?> event) {
            if (event.getAnnotatedType().getJavaClass().equals(Marker.class)) marked++;
        }

        void family(@Observes ProcessSyntheticAnnotatedType<? extends Parent> event) {
            family++;
        }

        void seen(@Observes ProcessAnnotatedType<Marker> event) {
            if (event.getAnnotatedType().getJavaClass() != Marker.class) throw new AssertionError();
            markers++;
        }

        void added(@Observes ProcessSyntheticAnnotatedType<Marker> event) {
            if (event.getSource() != this) throw new AssertionError("source");
            synthetic++;
        }

        void addedExtra(@Observes ProcessSyntheticAnnotatedType<Extra> event) {
            if (event.getSource() != this || event.getAnnotatedType().getJavaClass() != Extra.class)
                throw new AssertionError("late registration");
            extra++;
        }
        AfterDeploymentValidation validation;

        private void before(@Observes BeforeBeanDiscovery event, BeanManager manager) {
            event.addAnnotatedType(manager.createAnnotatedType(Marker.class), "first");
            event.addAnnotatedType(manager.createAnnotatedType(Marker.class), "second");
            event.addAnnotatedType(manager.createAnnotatedType(Marker.class), new String("first"));
            event.addAnnotatedType(manager.createAnnotatedType(Marker.class), null);
            advance(event, 1);
        }

        // Declare the later observer first to distinguish priority from declaration order.
        void later(@Observes @Priority(200) AfterBeanDiscovery event) {
            advance(event, 4);
        }

        void earlier(@Observes @Priority(100) AfterBeanDiscovery event) {
            Class<ServletCdiExtensionPhasesProbe> type = ServletCdiExtensionPhasesProbe.class;
            if (event.getAnnotatedType(type, null).getJavaClass() != type
                    || event.getAnnotatedType(type, "missing") != null
                    || event.getAnnotatedType(String.class, null) != null
                    || event.getAnnotatedTypes(String.class).iterator().hasNext())
                throw new AssertionError("discovered types");
            var types = event.getAnnotatedTypes(type).iterator();
            if (!types.hasNext() || types.next().getJavaClass() != type || types.hasNext())
                throw new AssertionError("discovered type list");
            if (markers != 4 || synthetic != 3 || extra != 1 || family != 3 || marked != 4)
                throw new AssertionError("events " + markers + "/" + synthetic + "/" + extra
                        + "/" + family + "/" + marked);
            int count = 0;
            for (var entry : event.getAnnotatedTypes(Marker.class)) {
                if (entry.getJavaClass() != Marker.class) throw new AssertionError();
                count++;
            }
            if (count != 4 || event.getAnnotatedType(Marker.class, null) == null
                    || event.getAnnotatedType(Marker.class, new String("first")) == null
                    || event.getAnnotatedType(Marker.class, "second") == null
                    || event.getAnnotatedType(Extra.class, "first") != null
                    || event.getAnnotatedType(Extra.class, null) != null
                    || event.getAnnotatedType(Extra.class, "late") == null)
                throw new AssertionError("registered types: " + count);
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
