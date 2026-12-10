import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.Serializable;
import java.io.StreamCorruptedException;
import java.util.Hashtable;
import java.util.Map;
import java.util.Set;

public final class SerializedHashtablesProbe {
    private static final class TrackedTable extends Hashtable<String, Object> {
        private static final long serialVersionUID = 1L;
        Marker marker;

        TrackedTable() {
            super(17, 0.5f);
        }

        void insert(String key, Object value) {
            super.put(key, value);
        }

        int count() {
            return super.size();
        }

        @Override
        public Object put(String key, Object value) {
            throw new AssertionError("Serialization used a virtual put");
        }

        @Override
        public Set<Map.Entry<String, Object>> entrySet() {
            throw new AssertionError("Serialization used a virtual entrySet");
        }

        @Override
        public int size() {
            throw new AssertionError("Serialization used a virtual size");
        }
    }

    private static final class Marker implements Serializable {
        private static final long serialVersionUID = 2L;
        TrackedTable owner;
        transient int beforeInsert;

        private void writeObject(ObjectOutputStream output) throws IOException {
            if (Thread.holdsLock(owner)) {
                throw new AssertionError("Hashtable stayed locked during nested writeObject");
            }
            owner.insert("Aa", "mutation");
            owner.insert("late", "new");
            output.defaultWriteObject();
        }

        private void readObject(ObjectInputStream input) throws IOException, ClassNotFoundException {
            input.defaultReadObject();
            beforeInsert = owner.count();
        }
    }

    private static Object[] graph() {
        TrackedTable table = new TrackedTable();
        Marker marker = new Marker();
        marker.owner = table;
        table.marker = marker;
        String shared = new String("original");
        table.insert("Aa", shared);
        table.insert("BB", shared);
        table.insert("owner", table);
        table.insert("marker", marker);
        return new Object[] { table, shared, marker };
    }

    private static void inspect(Object[] contents) {
        TrackedTable table = (TrackedTable) contents[0];
        String shared = (String) contents[1];
        Marker marker = (Marker) contents[2];
        System.out.println("table " + table.count() + " " + table.containsKey("late"));
        System.out.println("aliases " + (table.get("Aa") == shared) + " " + (table.get("BB") == shared)
                + " " + (table.get("owner") == table) + " " + (table.get("marker") == marker)
                + " " + (table.marker == marker) + " " + (marker.owner == table));
        System.out.println("count during nested read " + marker.beforeInsert);
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(Hashtable.class);
        System.out.println(descriptor.getName() + " " + descriptor.getSerialVersionUID());
        for (ObjectStreamField field : descriptor.getFields()) {
            System.out.println(field.getName() + " " + field.getTypeCode());
        }
    }

    public static void main(String[] args) throws Exception {
        String mode = args[0];
        if (mode.equals("read") || mode.equals("repack") || mode.equals("read-invalid")) {
            ObjectInputStream input = new ObjectInputStream(System.in);
            if (mode.equals("read-invalid")) {
                try {
                    input.readObject();
                    throw new AssertionError("Accepted invalid Hashtable stream");
                } catch (StreamCorruptedException expected) {
                    System.out.println(expected.getClass().getName() + " " + expected.getMessage());
                }
                return;
            }
            Object value = input.readObject();
            if (mode.equals("read")) {
                inspect((Object[]) value);
            } else {
                emit(value);
            }
            return;
        }
        if (mode.equals("emit")) {
            Object[] contents = graph();
            emit(contents);
            TrackedTable table = (TrackedTable) contents[0];
            if (table.count() != 5 || !"mutation".equals(table.get("Aa"))) {
                throw new AssertionError("Nested serialization did not mutate the original table");
            }
        } else if (mode.equals("emit-capacity")) {
            Hashtable<String, String> table = new Hashtable<String, String>(101, 0.25f);
            for (int i = 0; i < 10; i++) {
                table.put("key-" + i, "value-" + i);
            }
            emit(table);
        } else {
            Hashtable<String, String> table = new Hashtable<String, String>();
            table.put(new String("first-key"), "first-value");
            table.put(new String("second-key"), "second-value");
            emit(table);
        }
    }

    private static void emit(Object value) throws IOException {
        ObjectOutputStream output = new ObjectOutputStream(System.out);
        output.writeObject(value);
        output.flush();
    }
}
