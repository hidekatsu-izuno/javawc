import java.beans.IndexedPropertyChangeEvent;
import java.beans.PropertyChangeEvent;
import java.beans.PropertyChangeListener;
import java.beans.PropertyChangeListenerProxy;
import java.beans.PropertyChangeSupport;
import java.util.EventListenerProxy;

public final class PropertyChangeSupportProbe {
    public static void main(String[] args) {
        PropertyChangeSupport changes = new PropertyChangeSupport("owner");
        StringBuilder calls = new StringBuilder();
        PropertyChangeListener global = event -> record(calls, "all", event);
        PropertyChangeListener one = event -> record(calls, "one", event);
        PropertyChangeListener two = event -> record(calls, "two", event);
        System.out.println("empty=" + changes.hasListeners("a") + "/" + changes.getPropertyChangeListeners().length);
        changes.addPropertyChangeListener((PropertyChangeListener) null);
        changes.addPropertyChangeListener(null, one);
        changes.addPropertyChangeListener(global);
        changes.addPropertyChangeListener("a", one);
        changes.addPropertyChangeListener(new PropertyChangeListenerProxy("a", two));
        changes.addPropertyChangeListener("a", new PropertyChangeListenerProxy("other", two));
        PropertyChangeListenerProxy proxy = (PropertyChangeListenerProxy) changes.getPropertyChangeListeners()[1];
        EventListenerProxy<?> base = proxy;
        System.out.println("proxy=" + proxy.getPropertyName() + "/" + (base.getListener() == one)
                + "/" + changes.getPropertyChangeListeners().length + "/"
                + changes.getPropertyChangeListeners(null).length + "/" + changes.hasListeners("other"));

        PropertyChangeListener[] detached = changes.getPropertyChangeListeners("a");
        detached[0] = null;
        changes.firePropertyChange("a", 3, 3);
        changes.firePropertyChange("a", true, true);
        changes.firePropertyChange("a", "same", new String("same"));
        changes.fireIndexedPropertyChange("a", 5, false, false);
        System.out.println("suppressed=" + calls.length());
        changes.firePropertyChange("a", 3, 4);
        changes.removePropertyChangeListener(new PropertyChangeListenerProxy("a", two));
        changes.fireIndexedPropertyChange("a", 5, false, true);
        changes.firePropertyChange("other", null, null);
        changes.firePropertyChange(null, "wrong", "right");
        System.out.println(calls);

        PropertyChangeEvent provided = new IndexedPropertyChangeEvent("manual", "a", 10, 14, 2);
        provided.setPropagationId("propagated");
        System.out.println(provided.toString());
        changes.firePropertyChange(provided);
        changes.removePropertyChangeListener("a", one);
        changes.removePropertyChangeListener("a", two);
        changes.removePropertyChangeListener(global);
        System.out.println("removed=" + changes.hasListeners("a") + "/"
                + changes.getPropertyChangeListeners().length);

        PropertyChangeSupport mutation = new PropertyChangeSupport("mutable");
        StringBuilder sequence = new StringBuilder();
        PropertyChangeListener after = e -> sequence.append("after/");
        PropertyChangeListener initial = e -> sequence.append("initial/");
        PropertyChangeListener actor = e -> {
            sequence.append("actor/");
            mutation.removePropertyChangeListener("x", initial);
            mutation.addPropertyChangeListener("x", after);
        };
        mutation.addPropertyChangeListener(actor);
        mutation.addPropertyChangeListener("x", initial);
        mutation.firePropertyChange("x", 0, 1);
        mutation.firePropertyChange("x", 1, 2);
        System.out.println("snapshot=" + sequence);

        try {
            new PropertyChangeSupport(null);
        } catch (NullPointerException failure) {
            System.out.println("null-source=" + failure.getClass().getSimpleName());
        }
    }

    private static void record(StringBuilder calls, String tag, PropertyChangeEvent event) {
        calls.append(tag).append(':').append(event.getPropertyName()).append(':')
                .append(event.getOldValue()).append('>').append(event.getNewValue());
        if (event instanceof IndexedPropertyChangeEvent) {
            calls.append('#').append(((IndexedPropertyChangeEvent) event).getIndex());
        }
        calls.append(';');
    }
}
