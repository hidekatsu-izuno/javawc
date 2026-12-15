package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.NotificationOptions;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.event.ObservesAsync;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.spi.EventMetadata;
import jakarta.enterprise.util.AnnotationLiteral;
import jakarta.enterprise.util.TypeLiteral;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.ParameterizedType;

@Dependent
@WebServlet("/")
public class ServletCdiEventSelectionProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Marker {}
    public static class Mark extends AnnotationLiteral<Marker> implements Marker {}

    public static class Box<T> { String trace = ""; }
    public static class Child<T> extends Box<T> {}

    @Dependent public static class Listener {
        private void check(EventMetadata metadata, Class<?> raw, Class<?> argument) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getRawType() != raw || type.getActualTypeArguments()[0] != argument)
                throw new AssertionError("incorrect selected type");
        }

        public void strings(@Observes @Priority(10) Box<String> event, EventMetadata metadata) {
            check(metadata, event.getClass(), String.class);
            event.trace += "S";
        }

        public void integers(@Observes Box<Integer> event, EventMetadata metadata) {
            check(metadata, Box.class, Integer.class);
            event.trace += "I";
        }

        public void child(@Observes @Priority(20) Child<String> event, EventMetadata metadata) {
            check(metadata, Child.class, String.class);
            event.trace += "C";
        }

        public void marked(@Observes @Priority(30) @Marker Box<String> event) { event.trace += "M"; }

        public void async(@ObservesAsync @Marker Child<String> event, EventMetadata metadata) {
            check(metadata, Child.class, String.class);
            event.trace += "A";
        }

        public void wildcard(@Observes @Priority(50) Box<?> event, EventMetadata metadata) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getActualTypeArguments()[0] instanceof java.lang.reflect.WildcardType)
                event.trace += "W";
        }

        public void wrong(@Observes Child<Integer> event) { throw new AssertionError("wrong child"); }
        public void wrongBox(@Observes Box<Long> event) { throw new AssertionError("wrong box"); }
    }

    @Inject @Any Event<Object> events;

    public String result() {
        var strings = events.select(new TypeLiteral<Box<String>>() {});
        var integers = events.select(new TypeLiteral<Box<Integer>>() {});
        var marked = strings.select(new Mark());
        var first = new Box<String>();
        var second = new Box<Integer>();
        var third = new Box<String>();
        var child = new Child<String>();
        var last = new Box<String>();
        strings.fire(first);
        integers.fire(second);
        marked.fire(third);
        marked.fire(child);
        marked.fireAsync(child, NotificationOptions.ofExecutor(Runnable::run)).toCompletableFuture().join();
        strings.fire(last);
        var wildcard = new Box<String>();
        events.select(new TypeLiteral<Box<?>>() {}).fire(wildcard);
        return first.trace + "/" + second.trace + "/" + third.trace + "/" + child.trace + "/" + last.trace + "/" + wildcard.trace;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
