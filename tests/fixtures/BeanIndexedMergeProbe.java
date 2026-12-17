import java.beans.*;
import java.lang.reflect.Method;

public class BeanIndexedMergeProbe {
    public static class Example {
        public int[] getArray() { return null; }
        public void setArray(int[] values) {}
        public String[] getTexts() { return null; }
        public String getScalar() { return null; }
        public int getItem(int index) { return 0; }
        public void setItem(int index, int value) {}
        public String getText(int index) { return null; }
        public void setText(int index, String value) {}
        public Number getNumber(int index) { return null; }
        public void setNumber(int index, Number value) {}
        public Integer getInteger(int index) { return null; }
        public void setInteger(int index, Integer value) {}
    }
    static final String[][] CASES = {
        {"match", "Array", "Item/Item"},
        {"reverse", "Item/Item", "Array"},
        {"different", "Texts", "Item/Item"},
        {"scalar", "Scalar", "Item/Item"},
        {"getter", "Texts", "Item/"},
        {"setter", "Texts", "/Item"},
        {"complete", "Both", "Text/"},
        {"arrayFirst", "Array", "Text/"},
        {"arrayLast", "Text/", "Array"},
        {"same", "Item/", "/Item"},
        {"reader", "Item/", "/Text"},
        {"writer", "/Text", "Item/"},
        {"narrow", "Number/", "/Integer"},
        {"wide", "Integer/", "/Number"},
        {"twoGetters", "Item/", "Text/"},
        {"twoSetters", "/Item", "/Text"},
        {"replace", "Item/Item", "Text/Text"},
        {"replaceRead", "Item/Item", "Text/"},
        {"replaceWrite", "Item/Item", "/Text"}
    };
    static int current;
    static PropertyDescriptor[] descriptors(int col) {
        PropertyDescriptor[] result = new PropertyDescriptor[1];
        for (int i = 0; i < result.length; i++) {
            String name = CASES[current][0], spec = CASES[current][col];
            int separator = spec.indexOf('/');
            try {
                if (separator < 0) {
                    boolean both = spec.equals("Both");
                    result[i] = new PropertyDescriptor(name, Example.class,
                            both ? "getArray" : "get" + spec, both ? "setArray" : null);
                } else {
                    String read = separator == 0 ? null : "get" + spec.substring(0, separator);
                    String write = separator + 1 == spec.length() ? null : "set" + spec.substring(separator + 1);
                    result[i] = new IndexedPropertyDescriptor(name, Example.class, null, null, read, write);
                }
                result[i].setDisplayName(col == 1 ? "extra" : "main");
            } catch (IntrospectionException e) { throw new AssertionError(e); }
        }
        return result;
    }
    public static class Extra extends SimpleBeanInfo {
        public PropertyDescriptor[] getPropertyDescriptors() { return descriptors(1); }
    }
    public static class ExampleBeanInfo extends SimpleBeanInfo {
        public BeanInfo[] getAdditionalBeanInfo() { return new BeanInfo[]{new Extra()}; }
        public PropertyDescriptor[] getPropertyDescriptors() { return descriptors(2); }
    }
    static String method(Method m) { return m == null ? "-" : m.getName(); }
    static String type(Class<?> c) { return c == null ? "-" : c.getSimpleName(); }
    public static void main(String[] args) throws Exception {
        for (current = 0; current < CASES.length; current++) {
            Introspector.flushFromCaches(Example.class);
            PropertyDescriptor d;
            try {
                d = Introspector.getBeanInfo(Example.class).getPropertyDescriptors()[0];
            } catch (AssertionError error) {
                System.out.println(CASES[current][0] + " " + error.getCause());
                continue;
            }
            String line = d.getName() + " " + d.getDisplayName() + " " + type(d.getPropertyType())
                    + " " + method(d.getReadMethod()) + " " + method(d.getWriteMethod());
            if (d instanceof IndexedPropertyDescriptor) {
                IndexedPropertyDescriptor p = (IndexedPropertyDescriptor) d;
                line += " " + type(p.getIndexedPropertyType()) + " " + method(p.getIndexedReadMethod())
                        + " " + method(p.getIndexedWriteMethod());
            }
            System.out.println(line);
        }
    }
}
