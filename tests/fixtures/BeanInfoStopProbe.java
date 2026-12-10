import java.beans.BeanInfo;
import java.beans.IntrospectionException;
import java.beans.Introspector;
import java.beans.PropertyChangeListener;
import java.beans.PropertyDescriptor;
import java.lang.reflect.Method;

public class BeanInfoStopProbe {
    public interface SharedProperty {
        default String getShared() { return "shared"; }
    }

    public interface FreshProperty {
        default String getFresh() { return "fresh"; }
    }

    public static class Root implements SharedProperty {
        public String getRoot() { return "root"; }
        public void setSplit(String value) {}
        public void addPropertyChangeListener(PropertyChangeListener listener) {}
        public void removePropertyChangeListener(PropertyChangeListener listener) {}
    }

    public static class Middle extends Root {
        public String getMiddle() { return "middle"; }
    }

    public static class Leaf extends Middle implements FreshProperty {
        public String getSplit() { return "leaf"; }
    }

    public static class Reintroduced extends Middle implements SharedProperty {
        public String getRecurrence() { return "reintroduced"; }
    }

    public static void main(String[] args) throws Exception {
        print(Leaf.class, null);
        print(Leaf.class, Object.class);
        print(Leaf.class, Root.class);
        print(Leaf.class, Middle.class);
        print(Reintroduced.class, Middle.class);
        print(SharedProperty.class, Object.class);
        print(Leaf.class, SharedProperty.class);
        print(Leaf.class, Leaf.class);
        print(Leaf.class, String.class);

        BeanInfo defaults = Introspector.getBeanInfo(Leaf.class);
        System.out.println("cached=" + (defaults == Introspector.getBeanInfo(Leaf.class, (Class<?>) null))
                + "|" + (defaults == Introspector.getBeanInfo(Leaf.class, Introspector.USE_ALL_BEANINFO))
                + "|" + (defaults == Introspector.getBeanInfo(Leaf.class, null, Introspector.USE_ALL_BEANINFO)));
        System.out.println("fresh=" + (defaults != Introspector.getBeanInfo(Leaf.class, Introspector.IGNORE_IMMEDIATE_BEANINFO))
                + "|" + (defaults != Introspector.getBeanInfo(Leaf.class, null, Introspector.IGNORE_ALL_BEANINFO))
                + "|" + (Introspector.getBeanInfo(Leaf.class, Root.class) != Introspector.getBeanInfo(Leaf.class, Root.class)));
        System.out.println("ignore-all=" + properties(Introspector.getBeanInfo(Leaf.class, Root.class,
                Introspector.IGNORE_ALL_BEANINFO)));

        Method overload = Introspector.class.getMethod("getBeanInfo", Class.class, Class.class, int.class);
        System.out.println(overload.toGenericString());
        System.out.println(overload.getExceptionTypes()[0].getName());
        for (String field : new String[] {"USE_ALL_BEANINFO", "IGNORE_IMMEDIATE_BEANINFO", "IGNORE_ALL_BEANINFO"}) {
            System.out.println(field + "=" + Introspector.class.getField(field).getInt(null));
        }
    }

    private static void print(Class<?> bean, Class<?> stop) throws Exception {
        String label = bean.getSimpleName() + "/" + (stop == null ? "-" : stop.getSimpleName()) + ":";
        try {
            System.out.println(label + properties(Introspector.getBeanInfo(bean, stop)));
        } catch (IntrospectionException failure) {
            System.out.println(label + failure.getMessage());
        }
    }

    private static String properties(BeanInfo info) {
        StringBuilder line = new StringBuilder();
        for (PropertyDescriptor property : info.getPropertyDescriptors()) {
            line.append(' ').append(property.getName()).append('/')
                    .append(property.isBound()).append('/').append(property.getWriteMethod() != null);
        }
        return line.toString();
    }
}
