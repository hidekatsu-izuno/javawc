package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.event.ObservesAsync;
import jakarta.enterprise.event.Reception;
import jakarta.enterprise.event.TransactionPhase;
import jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension;
import jakarta.enterprise.inject.build.compatible.spi.Messages;
import jakarta.enterprise.inject.build.compatible.spi.ObserverInfo;
import jakarta.enterprise.inject.build.compatible.spi.Registration;
import jakarta.enterprise.inject.build.compatible.spi.Validation;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiObserversProbe extends HttpServlet {
    public interface Signal {}
    public static class Notice implements Signal {}
    public static class Other {}
    public static class Envelope<T> {}
    @Dependent public static class Label {
        String text() { return "received"; }
    }

    @ApplicationScoped public static class Listener {
        private String result;
        public void reset() { result = "pending"; }
        public String value() { return result; }

        public void receive(Label label, @Priority(42)
                @Observes(notifyObserver = Reception.IF_EXISTS, during = TransactionPhase.AFTER_SUCCESS)
                Notice incoming) {
            result = label.text();
        }

        public void deferred(@ObservesAsync Notice later) { result = "unexpected async"; }
        public void generic(@Observes Envelope<Notice> wrapped) { result = "unexpected generic"; }
        public void unrelated(@Observes Other ignored) { result = "unexpected type"; }
    }

    public static class Extension implements BuildCompatibleExtension {
        private int sync, async, generic;

        @Registration(types = Envelope.class)
        public void generic(ObserverInfo observer) {
            if (!observer.eventType().isParameterizedType()
                    || !observer.eventType().asParameterizedType().genericClass().declaration()
                            .name().equals("probe.ServletCdiObserversProbe$Envelope")
                    || !observer.observerMethod().declaringClass().name().equals(observer.declaringClass().name()))
                throw new AssertionError("unexpected generic event");
            generic++;
        }

        private ObserverInfo saved;

        @Registration(types = Signal.class)
        public void inspect(Messages messages, ObserverInfo observer) {
            if (observer.isSynthetic()
                    || !observer.declaringClass().name().equals("probe.ServletCdiObserversProbe$Listener")
                    || !observer.bean().scope().name().equals("jakarta.enterprise.context.ApplicationScoped")
                    || !observer.eventType().asClass().declaration().name().equals("probe.ServletCdiObserversProbe$Notice"))
                throw new AssertionError("unexpected observer");
            if (observer.isAsync()) {
                // Weld 6.0.3 eventParameter() only recognizes @Observes.
                if (!observer.observerMethod().name().equals("deferred")
                        || observer.priority() != 2500
                        || observer.reception() != Reception.ALWAYS
                        || observer.transactionPhase() != TransactionPhase.IN_PROGRESS)
                    throw new AssertionError("unexpected async metadata");
                async++;
                messages.info("observer-deferred");
            } else {
                if (!observer.observerMethod().name().equals("receive")
                        || !observer.eventParameter().name().equals("incoming")
                        || observer.priority() != 42
                        || observer.reception() != Reception.IF_EXISTS
                        || observer.transactionPhase() != TransactionPhase.AFTER_SUCCESS)
                    throw new AssertionError("unexpected sync metadata");
                saved = observer;
                sync++;
                messages.info("observer-receive");
            }
        }

        @Validation public void validate(Messages messages) {
            if (generic != 1 || sync != 1 || async != 1 || !saved.eventParameter().declaringMethod().name().equals("receive"))
                messages.error("unexpected observer registration");
            else messages.info("observer-checked");
        }
    }

    @Inject Event<Notice> events;
    @Inject Listener listener;

    public String result() {
        listener.reset();
        events.fire(new Notice());
        return listener.value();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
