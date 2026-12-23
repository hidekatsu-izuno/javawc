import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.EventListener;
import javax.swing.event.EventListenerList;

public class OptionalSwingListeners {
    private static boolean initialized;

    // Resolving the interface during deserialization must not initialize it.
    public interface Listener extends EventListener {
        boolean MARKER = markInitialized();
    }

    private static boolean markInitialized() {
        initialized = true;
        return true;
    }

    private static final class Registered implements Listener, Serializable {
        private static final long serialVersionUID = 1L;
    }

    public static void main(String[] args) throws Exception {
        EventListenerList listeners = new EventListenerList();
        listeners.add(Listener.class, new Registered());
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(listeners);
        }
        if (initialized) throw new AssertionError("listener initialized before reading");
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            EventListenerList restored = (EventListenerList) in.readObject();
            Listener[] result = restored.getListeners(Listener.class);
            if (result.length != 1 || !(result[0] instanceof Registered))
                throw new AssertionError("lost listener");
            if (initialized) throw new AssertionError("reading initialized listener interface");
        }
        System.out.println("PASS Swing listener round trip");
    }
}
