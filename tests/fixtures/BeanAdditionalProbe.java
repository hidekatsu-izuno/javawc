import java.beans.*;
import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.EventListener;

public class BeanAdditionalProbe {
    public static class Example {
        public void setValue(int value) {}
        public int getValue() { return 1; }
        public int[] getItems() { return new int[0]; }
        public int getItems(int index) { return index; }
        public void setItems(int index, int value) {}
        public void send(int i) {}
        public void send(String s) {}
    }
    static PropertyDescriptor property(String name, String label) {
        try {
            PropertyDescriptor d = new PropertyDescriptor(name, Example.class, "getValue", null);
            d.setDisplayName(label);
            return d;
        } catch (IntrospectionException ex) { throw new AssertionError(ex); }
    }
    static MethodDescriptor method(Class<?> type, String label) {
        try {
            MethodDescriptor d = new MethodDescriptor(Example.class.getMethod("send", type));
            d.setDisplayName(label);
            return d;
        } catch (NoSuchMethodException ex) { throw new AssertionError(ex); }
    }
    static EventSetDescriptor event(String name) {
        try {
            return new EventSetDescriptor(name, EventListener.class, new Method[0], null, null);
        } catch (IntrospectionException ex) { throw new AssertionError(ex); }
    }
    static <T extends FeatureDescriptor> T mark(T d, boolean extra) {
        d.setValue("both", extra ? "first" : "last");
        if (extra) {
            d.setHidden(true);
            d.setExpert(true);
            d.setShortDescription("details");
            d.setValue("only", "extra");
        } else {
            d.setPreferred(true);
        }
        return d;
    }
    static void inspect(FeatureDescriptor d) {
        System.out.println(d.getDisplayName() + "/" + d.getShortDescription() + "/"
                + d.isExpert() + "/" + d.isHidden() + "/" + d.isPreferred() + "/"
                + d.getValue("only") + "/" + d.getValue("both"));
    }
    static PropertyDescriptor items(boolean indexed) {
        try {
            if (indexed) return new IndexedPropertyDescriptor("items", Example.class,
                    "getItems", null, "getItems", "setItems");
            return new PropertyDescriptor("items", Example.class, "getItems", null);
        } catch (IntrospectionException ex) { throw new AssertionError(ex); }
    }
    static MethodDescriptor original;
    public static class Extra extends SimpleBeanInfo {
        public PropertyDescriptor[] getPropertyDescriptors() {
            PropertyDescriptor d = mark(property("value", "extra"), true);
            d.setBound(true);
            try {
                d.setWriteMethod(Example.class.getMethod("setValue", int.class));
            } catch (Exception ex) { throw new AssertionError(ex); }
            return new PropertyDescriptor[]{property("alpha", "extra"), d, items(true)};
        }
        public MethodDescriptor[] getMethodDescriptors() {
            return new MethodDescriptor[]{mark(method(int.class, "extra"), true), method(String.class, "text")};
        }
        public EventSetDescriptor[] getEventSetDescriptors() {
            EventSetDescriptor d = mark(event("main"), true);
            d.setInDefaultEventSet(false);
            d.setUnicast(true);
            return new EventSetDescriptor[]{event("added"), d};
        }
    }
    public static class ExampleBeanInfo extends SimpleBeanInfo {
        public BeanInfo[] getAdditionalBeanInfo() {
            return new BeanInfo[]{new Extra(), new SimpleBeanInfo()};
        }
        public PropertyDescriptor[] getPropertyDescriptors() {
            return new PropertyDescriptor[]{mark(property("value", "primary"), false), items(false)};
        }
        public MethodDescriptor[] getMethodDescriptors() {
            original = mark(method(int.class, "number"), false);
            return new MethodDescriptor[]{original};
        }
        public EventSetDescriptor[] getEventSetDescriptors() {
            return new EventSetDescriptor[]{mark(event("main"), false)};
        }
        public int getDefaultPropertyIndex() { return 0; }
        public int getDefaultEventIndex() { return 0; }
    }
    public static void main(String[] args) throws Exception {
        BeanInfo info = Introspector.getBeanInfo(Example.class);
        for (PropertyDescriptor d : info.getPropertyDescriptors())
            System.out.println(d.getName() + "/" + d.getDisplayName());
        MethodDescriptor[] methods = info.getMethodDescriptors();
        String[] names = new String[methods.length];
        for (int i = 0; i < names.length; i++)
            names[i] = methods[i].getDisplayName() + "/" + methods[i].getMethod();
        Arrays.sort(names);
        System.out.println(Arrays.toString(names));
        EventSetDescriptor[] events = info.getEventSetDescriptors();
        String[] eventNames = new String[events.length];
        for (int i = 0; i < events.length; i++) eventNames[i] = events[i].getName();
        Arrays.sort(eventNames);
        System.out.println(Arrays.toString(eventNames));
        System.out.println(info.getPropertyDescriptors()[info.getDefaultPropertyIndex()].getName());
        System.out.println(events[info.getDefaultEventIndex()].getName());
        System.out.println(info.getAdditionalBeanInfo() == null);
        PropertyDescriptor p = info.getPropertyDescriptors()[info.getDefaultPropertyIndex()];
        inspect(p);
        System.out.println(p.isBound() + "/" + p.getWriteMethod());
        for (PropertyDescriptor d : info.getPropertyDescriptors()) {
            if (d instanceof IndexedPropertyDescriptor) {
                IndexedPropertyDescriptor indexed = (IndexedPropertyDescriptor) d;
                System.out.println(indexed.getIndexedReadMethod());
                System.out.println(indexed.getIndexedWriteMethod());
            }
        }
        for (MethodDescriptor m : methods) {
            if (m.getMethod().getParameterTypes()[0] == int.class) {
                inspect(m);
                m.setValue("both", "modified");
                inspect(original);
            }
        }
        EventSetDescriptor e = events[info.getDefaultEventIndex()];
        inspect(e);
        System.out.println(e.isInDefaultEventSet() + "/" + e.isUnicast());
    }
}
