import java.beans.*;
import java.lang.reflect.Method;

public class BeanDiscoveryScopeProbe {
    public static class Parent {
        public void addPropertyChangeListener(Object ignored) {}
        public void removePropertyChangeListener(Object ignored) {}
        public void addPropertyChangeListener(PropertyChangeListener listener) {}
        public void removePropertyChangeListener(PropertyChangeListener listener) {}
        public String getParent() { return "parent"; }
    }
    public static class Child extends Parent {
        public String getText() { return "child"; }
        public void addPropertyChangeListener(String name, PropertyChangeListener ignored) {}
        public String unrelated(String arg) { return arg; }
    }
    public static class WrongType {
        public void addPropertyChangeListener(String ignored) {}
        public void removePropertyChangeListener(PropertyChangeListener ignored) {}
        public int getValue() { return 1; }
    }
    public static class Static {
        public static void addPropertyChangeListener(PropertyChangeListener ignored) {}
        public static void removePropertyChangeListener(PropertyChangeListener ignored) {}
        public int getValue() { return 2; }
    }

    private static void bound(Class<?> type, Class<?> stop) throws Exception {
        BeanInfo info = Introspector.getBeanInfo(type, stop);
        for (PropertyDescriptor p : info.getPropertyDescriptors()) {
            System.out.println(type.getSimpleName() + "." + p.getName() + "=" + p.isBound());
        }
    }
    public static void main(String[] args) throws Exception {
        bound(Child.class, Object.class);
        bound(Child.class, Parent.class);
        bound(WrongType.class, Object.class);
        bound(Static.class, Object.class);
        // A later metadata request must still see methods unrelated to properties.
        for (MethodDescriptor d : Introspector.getBeanInfo(Child.class).getMethodDescriptors()) {
            if ("unrelated".equals(d.getName())) System.out.println("descriptor");
        }
        for (Method m : Child.class.getMethods()) {
            if ("unrelated".equals(m.getName())) System.out.println("reflection");
        }
    }
}
