import java.beans.*;
import java.lang.reflect.Method;

public class BeanIndexedDiscoveryProbe {
    public static class Parent {
        public String getItems(int i) { return "item" + i; }
        public String getParent(int i) { return null; }
    }
    public static class Example extends Parent {
        public String[] getItems() { return null; }
        public void setItems(String[] values) {}
        public void setItems(int i, String value) {}
        public void setItems(int i, Object value) {}
        public int getOnly(int i) { return i; }
        public void setOnly(int i, int n) throws PropertyVetoException {}
        public void setWrite(int i, String s) {}
        public Number getNarrow(int i) { return null; }
        public void setNarrow(int i, Integer n) {}
        public void setNarrow(int i, String s) {}
        public Integer getWide(int i) { return null; }
        public void setWide(int i, Number n) {}
        public String getScalar() { return null; }
        public String getScalar(int i) { return null; }
        public String[] getMismatch() { return null; }
        public int getMismatch(int i) { return 0; }
        public boolean isFlag(int i) { return false; }
        public int getLong(long i) { return 0; }
        public int getBoxed(Integer i) { return 0; }
        public void setBoxed(Integer i, int v) {}
        public void getVoid(int i) {}
        public static int getStatic(int i) { return 0; }
        public Example setFluent(int i, String s) { return this; }
        public void setPlain(int n) {}
    }
    static String type(Class<?> type) { return type == null ? "-" : type.getName(); }
    static void show(Class<?> stop) throws Exception {
        BeanInfo info = Introspector.getBeanInfo(Example.class, stop);
        for (PropertyDescriptor d : info.getPropertyDescriptors()) {
            System.out.println(d.getName() + " " + type(d.getPropertyType()) + " " + d.isConstrained());
            if (d instanceof IndexedPropertyDescriptor) {
                IndexedPropertyDescriptor p = (IndexedPropertyDescriptor)d;
                System.out.println(type(p.getIndexedPropertyType()));
                System.out.println(p.getIndexedReadMethod());
                System.out.println(p.getIndexedWriteMethod());
                if (d.getName().equals("items") && p.getIndexedReadMethod() != null)
                    System.out.println(p.getIndexedReadMethod().invoke(new Example(), 7));
            }
        }
    }
    public static void main(String[] args) throws Exception {
        show(Object.class);
        show(Parent.class);
    }
}
