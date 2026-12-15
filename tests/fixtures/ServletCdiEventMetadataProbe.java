package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.NotificationOptions;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.event.ObservesAsync;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.spi.EventMetadata;
import jakarta.enterprise.util.AnnotationLiteral;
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
public class ServletCdiEventMetadataProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Marker {}

    public static class MarkerLiteral extends AnnotationLiteral<Marker> implements Marker {}

    public static class Notice { String result = ""; }
    public static class Box<T> { String result = ""; }

    @Dependent public static class Inspector {
        String describe(EventMetadata metadata) {
            if (metadata.getType() != Notice.class) throw new AssertionError("unexpected event type");
            boolean any = false, marked = false, plain = false;
            for (var qualifier : metadata.getQualifiers()) {
                if (qualifier instanceof Any) any = true;
                if (qualifier instanceof Marker) marked = true;
                if (qualifier instanceof Default) plain = true;
            }
            if (!any || marked == plain || metadata.getQualifiers().size() != 2)
                throw new AssertionError("unexpected event qualifiers");
            return metadata.getInjectionPoint().getMember().getName() + (marked ? "+" : "-");
        }

        String describeBox(EventMetadata metadata, Class<?> expected) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getRawType() != Box.class || type.getActualTypeArguments()[0] != expected)
                throw new AssertionError("unexpected parameterized event type");
            return metadata.getInjectionPoint().getMember().getName();
        }
    }

    @Dependent public static class Listener {
        public void sync(EventMetadata metadata, @Observes Notice event, Inspector inspector) {
            event.result += "S" + inspector.describe(metadata);
        }

        public void async(Inspector inspector, @ObservesAsync @Marker Notice event, EventMetadata metadata) {
            event.result += "A" + inspector.describe(metadata);
        }

        public void strings(@Observes Box<String> event, EventMetadata metadata, Inspector inspector) {
            event.result += "T" + inspector.describeBox(metadata, String.class);
        }

        public void numbers(@Observes Box<Integer> event, Inspector inspector, EventMetadata metadata) {
            event.result += "N" + inspector.describeBox(metadata, Integer.class);
        }
    }

    @Inject Event<Notice> plain;
    @Inject @Marker Event<Notice> marked;
    @Inject @Any Event<Notice> any;
    @Inject Event<Box<String>> strings;
    @Inject Event<Box<Integer>> numbers;

    public String result() {
        Notice first = new Notice();
        Notice second = new Notice();
        Notice third = new Notice();
        plain.fire(first);
        marked.fire(second);
        Event<Notice> selected = any.select(new MarkerLiteral());
        selected.fire(third);
        var options = NotificationOptions.ofExecutor(Runnable::run);
        selected.fireAsync(third, options).toCompletableFuture().join();
        Box<String> text = new Box<>();
        Box<Integer> number = new Box<>();
        strings.fire(text);
        numbers.fire(number);
        return first.result + "/" + second.result + "/" + third.result + "/" + text.result + "/" + number.result;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
