package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.NotificationOptions;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.enterprise.inject.build.compatible.spi.ObserverInfo;
import jakarta.enterprise.inject.build.compatible.spi.Parameters;
import jakarta.enterprise.inject.build.compatible.spi.Registration;
import jakarta.enterprise.inject.build.compatible.spi.Synthesis;
import jakarta.enterprise.inject.build.compatible.spi.SyntheticComponents;
import jakarta.enterprise.inject.build.compatible.spi.SyntheticObserver;
import jakarta.enterprise.inject.build.compatible.spi.Validation;
import jakarta.enterprise.inject.spi.EventContext;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiSyntheticObserverProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Marker {}

    public static class MarkerLiteral extends jakarta.enterprise.util.AnnotationLiteral<Marker> implements Marker {}

    public static class Notice {
        String trace = "";
        String site;
    }

    @Dependent public static class Listener {
        public void first(@Observes @Priority(10) Notice n) { n.trace += "A"; }
        public void last(@Observes @Priority(30) Notice n) { n.trace += "C"; }
    }

    public static class Middle implements SyntheticObserver<Notice> {
        public void observe(EventContext<Notice> context, Parameters params) {
            if (context.getMetadata().getType() != Notice.class)
                throw new AssertionError("unexpected event type");
            if (context.getMetadata().getQualifiers().size() != 2)
                throw new AssertionError("expected Marker and Any");
            var point = context.getMetadata().getInjectionPoint();
            if (point.getBean().getBeanClass() != point.getMember().getDeclaringClass())
                throw new AssertionError("unexpected declaring bean");
            if (point.getAnnotated() instanceof jakarta.enterprise.inject.spi.AnnotatedParameter<?> parameter) {
                context.getEvent().site = (point.getMember() instanceof java.lang.reflect.Constructor
                        ? "constructor" : point.getMember().getName()) + parameter.getPosition();
            } else {
                context.getEvent().site = point.getMember().getName();
            }
            String letter = params.get("letter", String.class);
            if (!letter.equals(params.get("letters", String[].class)[0]))
                throw new AssertionError("observer parameters");
            context.getEvent().trace += letter;
        }
    }

    public static class Extension implements BuildCompatibleExtension {
        private int ordinary, synthetic;
        private boolean synthesized;

        @Registration(types = Notice.class)
        public void inspect(ObserverInfo observer) {
            if (observer.isSynthetic()) {
                if (!synthesized || observer.priority() != (observer.isAsync() ? 40 : 20)
                        || !observer.declaringClass().name().equals("probe.ServletCdiSyntheticObserverProbe$Listener")
                        || !observer.eventType().asClass().declaration().name().equals("probe.ServletCdiSyntheticObserverProbe$Notice"))
                    throw new AssertionError("unexpected synthetic observer");
                synthetic++;
            } else {
                if (synthesized) throw new AssertionError("ordinary observer registered twice");
                ordinary++;
            }
        }

        @Synthesis public void synthesize(SyntheticComponents components) {
            if (ordinary != 2) throw new AssertionError("missing ordinary observer");
            synthesized = true;
            components.addObserver(Notice.class).declaringClass(Listener.class)
                    .qualifier(Marker.class).priority(20)
                    .withParam("letter", "B").withParam("letters", new String[]{"B"})
                    .observeWith(Middle.class);
            components.addObserver(Notice.class).declaringClass(Listener.class)
                    .qualifier(Marker.class).priority(40).async(true)
                    .withParam("letter", "D").withParam("letters", new String[]{"D"})
                    .observeWith(Middle.class);
        }

        @Validation public void validate(Messages messages) {
            if (synthetic != 2) messages.error("missing synthetic observer");
        }
    }

    @Dependent public static class Source {
        final Event<Notice> constructed;
        Event<Notice> initialized;

        @Inject public Source(@Marker Event<Notice> event) { constructed = event; }
        @Inject void configure(Event<Notice> unused, @Marker Event<Notice> event) { initialized = event; }
    }

    @Inject Source source;
    @Inject @Marker Event<Notice> marked;
    @Inject Event<Notice> unmarked;
    @Inject @jakarta.enterprise.inject.Any Event<Notice> any;

    public String result() {
        Notice first = new Notice();
        Notice second = new Notice();
        marked.fire(first);
        unmarked.fire(second);
        Notice third = new Notice();
        any.select(new MarkerLiteral()).fire(third);
        NotificationOptions options = NotificationOptions.ofExecutor(Runnable::run);
        Notice fourth = marked.fireAsync(new Notice(), options).toCompletableFuture().join();
        Notice fifth = any.select(new MarkerLiteral()).fireAsync(new Notice(), options).toCompletableFuture().join();
        Notice sixth = new Notice();
        source.constructed.fire(sixth);
        Notice seventh = new Notice();
        source.initialized.fire(seventh);
        return first.trace + "/" + second.trace + "/" + third.trace + "/" + fourth.trace + "/" + fifth.trace
                + "/" + first.site + "/" + third.site + "/" + fourth.site + "/" + fifth.site
                + "/" + sixth.site + "/" + seventh.site;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
