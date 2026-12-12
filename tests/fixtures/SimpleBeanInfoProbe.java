import java.beans.*;
import java.lang.reflect.Method;

public class SimpleBeanInfoProbe {
    public static class Sample {
        public void send(String message) {}
    }
    public static void main(String[] args) throws Exception {
        BeanInfo defaults = new SimpleBeanInfo();
        System.out.println(defaults.getBeanDescriptor() == null);
        System.out.println(defaults.getPropertyDescriptors() == null);
        System.out.println(defaults.getMethodDescriptors() == null);
        System.out.println(defaults.getEventSetDescriptors() == null);
        System.out.println(defaults.getAdditionalBeanInfo() == null);
        System.out.println(defaults.getIcon(BeanInfo.ICON_COLOR_16x16) == null);
        System.out.println(defaults.getDefaultPropertyIndex());
        System.out.println(defaults.getDefaultEventIndex());
        Method send = Sample.class.getMethod("send", String.class);
        ParameterDescriptor message = new ParameterDescriptor();
        message.setName("message");
        MethodDescriptor descriptor = new MethodDescriptor(send, new ParameterDescriptor[]{message});
        BeanInfo specific = new SimpleBeanInfo() {
            public BeanDescriptor getBeanDescriptor() { return new BeanDescriptor(Sample.class); }
            public MethodDescriptor[] getMethodDescriptors() { return new MethodDescriptor[]{descriptor}; }
        };
        System.out.println(specific.getBeanDescriptor().getBeanClass() == Sample.class);
        MethodDescriptor first = specific.getMethodDescriptors()[0];
        System.out.println(first.getMethod().equals(send));
        System.out.println(first.getName());
        System.out.println(first.getParameterDescriptors()[0].getName());
        System.out.println(new MethodDescriptor(send).getParameterDescriptors() == null);
    }
}
