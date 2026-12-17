import java.beans.*;
import java.lang.reflect.Method;
import java.util.Arrays;

public class BeanMethodsProbe {
    public static void pair(int first, int second) {}
    public static class Parent {
        public Number value() { return 1; }
        public void send(String s) {}
        public void send(int i) {}
        private void hidden() {}
    }
    public interface Named {
        default String name() { return "bean"; }
    }
    public static class Child extends Parent implements Named {
        public Integer value() { return 2; }
        public static void reset() {}
        public void send(String s) {}
    }
    public static class Fallback extends Child {}
    public static class FallbackBeanInfo extends SimpleBeanInfo {}
    public static class Custom extends Child {}
    public static class CustomBeanInfo extends SimpleBeanInfo {
        public MethodDescriptor[] getMethodDescriptors() {
            try {
                MethodDescriptor md = new MethodDescriptor(Custom.class.getMethod("reset"));
                md.setDisplayName("custom");
                return new MethodDescriptor[]{md};
            } catch (NoSuchMethodException e) {
                throw new AssertionError(e);
            }
        }
    }
    static void show(BeanInfo info) {
        MethodDescriptor[] descriptors = info.getMethodDescriptors();
        System.out.println(descriptors == info.getMethodDescriptors());
        String[] names = new String[descriptors.length];
        for (int i = 0; i < names.length; i++) {
            MethodDescriptor d = descriptors[i];
            Method m = d.getMethod();
            names[i] = d.getName() + "/" + d.getDisplayName() + "/" + m;
        }
        Arrays.sort(names);
        System.out.println(Arrays.toString(names));
    }
    public static void main(String[] args) throws Exception {
        Method send = Parent.class.getMethod("send", String.class);
        ParameterDescriptor text = new ParameterDescriptor();
        text.setName("text");
        System.out.println(new MethodDescriptor(send));
        System.out.println(new MethodDescriptor(send, new ParameterDescriptor[] {text}));
        System.out.println(new MethodDescriptor(Child.class.getMethod("reset"), new ParameterDescriptor[0]));
        System.out.println(new MethodDescriptor(BeanMethodsProbe.class.getMethod("pair", int.class, int.class),
            new ParameterDescriptor[] {text, null}));
        show(Introspector.getBeanInfo(Child.class, Object.class));
        show(Introspector.getBeanInfo(Child.class, Parent.class));
        show(Introspector.getBeanInfo(Fallback.class, Object.class));
        show(Introspector.getBeanInfo(Custom.class));
        show(Introspector.getBeanInfo(Custom.class, Object.class, Introspector.IGNORE_ALL_BEANINFO));
    }
}
