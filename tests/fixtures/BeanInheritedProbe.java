import java.beans.*;
import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.EventListener;

public class BeanInheritedProbe {
    public static class Parent {
        public String getTitle() { return "title"; }
        public int getHidden() { return 0; }
        public void send() {}
    }
    public static class Child extends Parent {
        public String getChild() { return "child"; }
        public void send(int i) {}
    }
    public static class Grandchild extends Child {
        public int getAnother() { return 1; }
    }
    public static class Override extends Child {
        public String getOwn() { return "own"; }
    }
    static PropertyDescriptor property(String alias, Class<?> type, String getter) {
        try {
            return new PropertyDescriptor(alias, type, getter, null);
        } catch (IntrospectionException e) { throw new AssertionError(e); }
    }
    public static class ParentBeanInfo extends SimpleBeanInfo {
        public PropertyDescriptor[] getPropertyDescriptors() {
            PropertyDescriptor p = property("renamed", Parent.class, "getTitle");
            p.setValue("source", "parent");
            return new PropertyDescriptor[]{p};
        }
        public MethodDescriptor[] getMethodDescriptors() {
            try {
                MethodDescriptor m = new MethodDescriptor(Parent.class.getMethod("send"));
                m.setDisplayName("custom");
                return new MethodDescriptor[]{m};
            } catch (Exception e) { throw new AssertionError(e); }
        }
        public EventSetDescriptor[] getEventSetDescriptors() {
            try {
                return new EventSetDescriptor[]{new EventSetDescriptor("event", EventListener.class,
                        new Method[0], null, null)};
            } catch (IntrospectionException e) { throw new AssertionError(e); }
        }
        public int getDefaultPropertyIndex() { return 0; }
        public int getDefaultEventIndex() { return 0; }
    }
    public static class OverrideBeanInfo extends SimpleBeanInfo {
        public PropertyDescriptor[] getPropertyDescriptors() {
            return new PropertyDescriptor[]{property("alias", Override.class, "getOwn")};
        }
        public EventSetDescriptor[] getEventSetDescriptors() { return new EventSetDescriptor[0]; }
    }
    static void show(Class<?> type, Class<?> stop, int flags) throws Exception {
        BeanInfo info = Introspector.getBeanInfo(type, stop, flags);
        System.out.println(info.getBeanDescriptor().getBeanClass().getName());
        for (PropertyDescriptor p : info.getPropertyDescriptors())
            System.out.println(p.getName() + "/" + p.getValue("source"));
        MethodDescriptor[] methods = info.getMethodDescriptors();
        String[] names = new String[methods.length];
        for (int i = 0; i < methods.length; i++)
            names[i] = methods[i].getDisplayName() + "/" + methods[i].getMethod().getParameterCount();
        Arrays.sort(names);
        System.out.println(Arrays.toString(names));
        for (EventSetDescriptor e : info.getEventSetDescriptors()) System.out.println(e.getName());
        System.out.println(info.getDefaultPropertyIndex() + "/" + info.getDefaultEventIndex());
    }
    public static void main(String[] args) throws Exception {
        show(Child.class, null, Introspector.USE_ALL_BEANINFO);
        show(Grandchild.class, null, Introspector.USE_ALL_BEANINFO);
        show(Child.class, Parent.class, Introspector.USE_ALL_BEANINFO);
        show(Override.class, Object.class, Introspector.USE_ALL_BEANINFO);
        show(Override.class, Object.class, Introspector.IGNORE_IMMEDIATE_BEANINFO);
        show(Override.class, Object.class, Introspector.IGNORE_ALL_BEANINFO);
    }
}
