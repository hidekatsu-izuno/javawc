import java.io.*;

public class EmptyStreamFieldsProbe {
    static class Empty implements Serializable {
        private static final long serialVersionUID = 1L;
        private static final ObjectStreamField[] serialPersistentFields = ObjectStreamClass.NO_FIELDS;
        int ignored;
    }

    public static void main(String[] args) throws Exception {
        ObjectStreamField[] empty = ObjectStreamClass.NO_FIELDS;
        System.out.println(empty == ObjectStreamClass.NO_FIELDS);
        System.out.println(empty.length);
        System.out.println(empty.getClass().getName());
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(Empty.class);
        ObjectStreamField[] fields = descriptor.getFields();
        System.out.println(fields.length);
        System.out.println(fields == empty);
        System.out.println(fields == descriptor.getFields());
        System.out.println(descriptor.getField("ignored") == null);
    }
}
