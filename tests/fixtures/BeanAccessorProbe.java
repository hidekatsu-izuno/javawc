import java.beans.*;

public class BeanAccessorProbe {
    public static class Example {
        public Number getNumber() { return null; }
        public Integer getInteger() { return null; }
        public String getText() { return null; }
        public boolean getReady() { return false; }
        public boolean isReady() { return true; }
        public void setNumber(Number n) {}
        public void setInteger(Integer n) {}
        public void setText(String s) {}
    }

    static PropertyDescriptor[] descriptors(boolean primary) {
        String[][] cases = {
            {"exact", "getNumber", "setNumber"},
            {"narrow", "getNumber", "setInteger"},
            {"wide", "getInteger", "setNumber"},
            {"other", "getText", "setNumber"},
            {"reverse", "setNumber", "getText"},
            {"boolean", "isReady", "getReady"},
            {"preferIs", "getReady", "isReady"},
            {"covariant", "getNumber", "getInteger"},
            {"widen", "getInteger", "getNumber"},
            {"different", "getNumber", "getText"},
            {"both", "getNumber/setNumber", "getText/setText"},
            {"keep", "getNumber/setNumber", "setText"},
            {"replace", "getNumber/setNumber", "getText"},
            {"writers", "setNumber", "setText"}
        };
        PropertyDescriptor[] result = new PropertyDescriptor[cases.length];
        for (int i = 0; i < cases.length; i++) {
            String[] row = cases[i];
            String method = row[primary ? 2 : 1];
            int split = method.indexOf('/');
            String read = split >= 0 ? method.substring(0, split) : method.startsWith("set") ? null : method;
            String write = split >= 0 ? method.substring(split + 1) : method.startsWith("set") ? method : null;
            try {
                result[i] = new PropertyDescriptor(row[0], Example.class, read, write);
                result[i].setDisplayName(primary ? "primary" : "extra");
            } catch (IntrospectionException ex) { throw new AssertionError(ex); }
        }
        return result;
    }
    public static class Extra extends SimpleBeanInfo {
        public PropertyDescriptor[] getPropertyDescriptors() { return descriptors(false); }
    }
    public static class ExampleBeanInfo extends SimpleBeanInfo {
        public BeanInfo[] getAdditionalBeanInfo() { return new BeanInfo[]{new Extra()}; }
        public PropertyDescriptor[] getPropertyDescriptors() { return descriptors(true); }
    }
    public static void main(String[] args) throws Exception {
        for (PropertyDescriptor d : Introspector.getBeanInfo(Example.class).getPropertyDescriptors()) {
            System.out.println(d.getName() + " " + d.getDisplayName() + " " + d.getPropertyType().getSimpleName()
                    + " " + (d.getReadMethod() == null ? "-" : d.getReadMethod().getName())
                    + " " + (d.getWriteMethod() == null ? "-" : d.getWriteMethod().getName()));
        }
    }
}
