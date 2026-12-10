import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.util.EnumMap;
import java.util.Map;

public class SerializedEnumMapProbe {
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            Traced map = new Traced();
            map.put(Code.LAST, map);
            map.put(Code.MIDDLE, new Marker(map));
            map.put(Code.FIRST, null);
            map.armed = true;
            Object[] values = {map, Code.MIDDLE, Code.class, new EnumMap<None, Object>(None.class),
                               new EnumMap<Code, Object>(Code.class)};
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                out.writeObject(values);
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                check((Object[]) in.readObject());
            }
        }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    private static void check(Object[] values) {
        Traced map = (Traced) values[0];
        EnumMap none = (EnumMap) values[3];
        EnumMap<Code, Object> empty = (EnumMap<Code, Object>) values[4];
        Marker marker = (Marker) map.get(Code.MIDDLE);
        System.out.println("keys=" + map.keySet() + "/" + map.calls);
        System.out.println("identity=" + (map.get(Code.LAST) == map) + "/" + (marker.map == map)
                + "/" + (values[1] == Code.MIDDLE) + "/" + (values[2] == Code.class));
        System.out.println("value=" + map.containsKey(Code.FIRST) + "/" + (map.get(Code.FIRST) == null)
                + "/" + marker.sizeWhileReading + "/" + Code.MIDDLE.label());
        System.out.println("empty=" + empty.isEmpty() + "/" + none.isEmpty());
        try {
            none.put(Code.FIRST, "wrong key class");
            throw new AssertionError("the empty enum lost its key type");
        } catch (ClassCastException expected) {
            System.out.println(expected.getMessage());
        }
        empty.put(Code.MIDDLE, "now present");
        System.out.println("changed=" + empty + "/" + map.remove(Code.FIRST) + "/" + map.keySet());
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(EnumMap.class);
        System.out.println(descriptor.getSerialVersionUID() + "/" + descriptor.getFields()[0].getName());
    }

    private enum Code {
        FIRST,
        MIDDLE {
            @Override
            String label() {
                return "body";
            }
        },
        LAST;

        String label() {
            return "base";
        }
    }

    private enum None {}

    private static final class Traced extends EnumMap<Code, Object> {
        private static final long serialVersionUID = 23L;
        private transient boolean armed;
        private transient String calls;

        Traced() {
            super(Code.class);
        }

        @Override
        public Object put(Code key, Object value) {
            calls = calls == null ? key.name() : calls + "," + key.name();
            return super.put(key, value);
        }

        @Override
        public java.util.Set<Map.Entry<Code, Object>> entrySet() {
            if (armed) throw new AssertionError("EnumMap writeObject invoked entrySet");
            return super.entrySet();
        }
    }

    private static final class Marker implements Serializable {
        private static final long serialVersionUID = 31L;
        private final Traced map;
        private transient int sizeWhileReading;

        Marker(Traced map) {
            this.map = map;
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeWhileReading = map.size();
        }
    }
}
