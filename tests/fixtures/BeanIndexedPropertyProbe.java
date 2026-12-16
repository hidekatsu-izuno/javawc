import java.beans.IndexedPropertyDescriptor;
import java.beans.IntrospectionException;
import java.lang.reflect.Method;

public class BeanIndexedPropertyProbe {
    public static class Group {
        private String[] items = {"a", "b"};
        public String[] getItems() { return items; }
        public void setItems(String[] values) { items = values; }
        public String getItems(int index) { return items[index]; }
        public void setItems(int index, String value) { items[index] = value; }
        public String read(long index) { return ""; }
        public void write(int index, int number) {}
        public int count(int index) { return index; }
    }

    public static void main(String[] args) throws Exception {
        Class<Group> type = Group.class;
        IndexedPropertyDescriptor a = new IndexedPropertyDescriptor("items", type);
        IndexedPropertyDescriptor b = new IndexedPropertyDescriptor(
            "items", type, "getItems", "setItems", "getItems", "setItems");
        Method reader = type.getMethod("getItems", int.class);
        Method writer = type.getMethod("setItems", int.class, String.class);
        IndexedPropertyDescriptor c = new IndexedPropertyDescriptor("items",
            type.getMethod("getItems"), type.getMethod("setItems", String[].class), reader, writer);
        System.out.println(a.getPropertyType().getName() + ":" + a.getIndexedPropertyType().getName());
        System.out.println(a.equals(b) + ":" + a.equals(c) + ":" + (a.hashCode() == b.hashCode()));
        Group group = new Group();
        a.getIndexedWriteMethod().invoke(group, 1, "done");
        System.out.println(a.getIndexedReadMethod().invoke(group, 1));
        IndexedPropertyDescriptor indexed = new IndexedPropertyDescriptor("items", null, null, reader, null);
        indexed.setIndexedWriteMethod(writer);
        System.out.println(indexed.getPropertyType() == null);
        System.out.println(indexed.getIndexedPropertyType().getName());
        System.out.println(indexed.getIndexedWriteMethod().equals(writer));
        try {
            indexed.setIndexedReadMethod(type.getMethod("read", long.class));
        } catch (IntrospectionException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            indexed.setIndexedWriteMethod(type.getMethod("write", int.class, int.class));
        } catch (IntrospectionException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            new IndexedPropertyDescriptor("items", type.getMethod("getItems"), null,
                                          type.getMethod("count", int.class), null);
        } catch (IntrospectionException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(indexed.getIndexedReadMethod().equals(reader));
        System.out.println(indexed.getIndexedWriteMethod().equals(writer));
    }
}
