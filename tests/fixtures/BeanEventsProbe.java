import java.beans.*;
import java.util.EventListener;
import java.util.TooManyListenersException;

public class BeanEventsProbe {
    public interface URLListener extends EventListener {
        void changed(PropertyChangeEvent event);
        void unrelated(String name);
        void clear();
        void changed(PropertyChangeEvent[] events);
        void changed(PropertyChangeEvent event, int index);
        void changed(int index);
    }

    public static class Base {
        public void addPropertyChangeListener(PropertyChangeListener listener) {}
        public void removePropertyChangeListener(PropertyChangeListener listener) {}
    }

    public static class Source extends Base {
        public void addURLListener(URLListener listener) throws TooManyListenersException {}
        public void removeURLListener(URLListener listener) {}
        public void removeURLListener(Object unrelated) {}
        public URLListener[] getURLListeners(int index) { return null; }
        public URLListener[] getURLListeners() { return null; }
        public void addInvalidListener(URLListener listener) {}
        public void removeInvalidListener(URLListener listener) {}
    }

    public static class Incomplete {
        public void addURLListener(URLListener listener) {}
        public void removeURLListener(EventListener listener) {}
        public static void addPropertyChangeListener(PropertyChangeListener listener) {}
        public static void removePropertyChangeListener(PropertyChangeListener listener) {}
    }

    public static void main(String[] args) throws Exception {
        BeanInfo info = Introspector.getBeanInfo(Source.class);
        EventSetDescriptor[] sets = info.getEventSetDescriptors();
        System.out.println(sets.length);
        System.out.println(sets == info.getEventSetDescriptors());
        for (String name : new String[]{"URL", "propertyChange"}) {
            for (EventSetDescriptor event : sets) {
                if (!event.getName().equals(name)) continue;
                System.out.println(event.getName() + " " + event.getListenerType().getName());
                System.out.println(event.getAddListenerMethod().getName());
                System.out.println(event.getRemoveListenerMethod().getName());
                System.out.println(event.getRemoveListenerMethod().getParameterTypes()[0] == event.getListenerType());
                System.out.println(event.getGetListenerMethod() == null ? "-" : event.getGetListenerMethod().getName());
                System.out.println(event.isUnicast() + " " + event.isInDefaultEventSet());
                event.setUnicast(!event.isUnicast());
                event.setInDefaultEventSet(false);
                System.out.println(event.isUnicast() + " " + event.isInDefaultEventSet());
                System.out.println(event.getListenerMethods().length);
                System.out.println(event.getListenerMethods()[0].getName());
                MethodDescriptor[] handlers = event.getListenerMethodDescriptors();
                System.out.println(handlers.length + " " + handlers[0].getMethod().getName());
            }
        }
        System.out.println(Introspector.getBeanInfo(Source.class, Base.class).getEventSetDescriptors().length);
        System.out.println(Introspector.getBeanInfo(Incomplete.class).getEventSetDescriptors().length);
    }
}
