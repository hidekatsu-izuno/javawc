import java.beans.EventSetDescriptor;
import java.beans.IntrospectionException;
import java.beans.MethodDescriptor;
import java.lang.reflect.Method;
import java.util.EventListener;
import java.util.EventObject;

public class BeanEventSetProbe {
    public static final class PulseEvent extends EventObject {
        public PulseEvent(Object source) { super(source); }
    }
    public interface PulseListener extends EventListener {
        void start(PulseEvent event);
        void stop(PulseEvent event);
    }
    public static class Source {
        public void addBeanEventSetProbe$PulseListener(PulseListener listener) {}
        public void removeBeanEventSetProbe$PulseListener(PulseListener listener) {}
        public PulseListener[] getBeanEventSetProbe$PulseListeners() { return null; }
        public void attach(PulseListener listener) {}
        public void detach(PulseListener listener) {}
        public PulseListener[] attached() { return null; }
        public static void bad(PulseListener listener) {}
    }

    private static void show(EventSetDescriptor event) {
        System.out.println(event.getName() + "/" + (event.getListenerType() == PulseListener.class)
                + "/" + event.isInDefaultEventSet() + "/" + event.isUnicast());
        for (Method m : event.getListenerMethods()) System.out.println("callback=" + m.getName());
        for (MethodDescriptor d : event.getListenerMethodDescriptors())
            System.out.println("descriptor=" + d.getName());
        System.out.println(event.getAddListenerMethod().getName() + "/"
                + event.getRemoveListenerMethod().getName() + "/"
                + (event.getGetListenerMethod() == null ? "-" : event.getGetListenerMethod().getName()));
    }

    public static void main(String[] args) throws Exception {
        Class<?> src = Source.class;
        Class<?> type = PulseListener.class;
        String[] callbacks = {"stop", "start"};
        show(new EventSetDescriptor(src, "pulse", type, "start"));
        show(new EventSetDescriptor(src, "pulse", type, callbacks, "attach", "detach"));
        show(new EventSetDescriptor(src, "pulse", type, callbacks, "attach", "detach", "attached"));
        Method[] methods = {type.getMethod("stop", PulseEvent.class)};
        Method add = src.getMethod("attach", type);
        Method remove = src.getMethod("detach", type);
        Method getter = src.getMethod("attached");
        EventSetDescriptor explicit = new EventSetDescriptor("pulse", type, methods, add, remove);
        show(explicit);
        System.out.println("identity=" + (explicit.getListenerMethods() == methods));
        EventSetDescriptor withGetter = new EventSetDescriptor("pulse", type, methods, add, remove, getter);
        show(withGetter);
        System.out.println(withGetter);
        withGetter.setUnicast(true);
        withGetter.setInDefaultEventSet(false);
        System.out.println(withGetter);
        MethodDescriptor descriptor = new MethodDescriptor(methods[0]);
        descriptor.setName("custom");
        MethodDescriptor[] descriptors = {descriptor};
        EventSetDescriptor custom = new EventSetDescriptor("pulse", type, descriptors, add, remove);
        descriptors[0] = null;
        custom.getListenerMethodDescriptors()[0] = null;
        show(custom);
        EventSetDescriptor empty = new EventSetDescriptor("empty", type, (Method[]) null, null, null);
        System.out.println(empty);
        System.out.println("empty=" + (empty.getListenerMethods() == null)
                + "/" + (empty.getListenerMethodDescriptors() == null));
        for (String invalid : new String[]{"missing", "bad"}) {
            try {
                new EventSetDescriptor(src, "pulse", type, callbacks, invalid, "detach");
                throw new AssertionError(invalid);
            } catch (IntrospectionException expected) {
                System.out.println(expected.getMessage());
            }
        }
        try {
            new EventSetDescriptor(src, "wrong", type, "start");
            throw new AssertionError();
        } catch (IntrospectionException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
