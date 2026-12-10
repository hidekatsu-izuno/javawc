import java.io.IOException;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.ObjectStreamField;
import java.io.Serializable;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

public class SerializedHashMapsProbe {
    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "emit":
                write(graph());
                break;
            case "read":
                check((Object[]) read());
                break;
            case "repack":
                write(read());
                break;
            case "emit-collisions":
                HashMap<String, String> collisions = new HashMap<>();
                collisions.put("Aa", "first");
                collisions.put("BB", "second");
                collisions.put("Ea", "third");
                write(collisions);
                break;
            case "read-collisions":
                @SuppressWarnings("unchecked")
                HashMap<String, String> decoded = (HashMap<String, String>) read();
                System.out.println(new TreeMap<>(decoded));
                break;
            case "read-invalid":
                try {
                    read();
                    throw new AssertionError("invalid map stream was accepted");
                } catch (InvalidObjectException invalid) {
                    System.out.println(invalid.getMessage());
                }
                break;
            default:
                throw new IllegalArgumentException(args[0]);
        }
    }

    private static void write(Object value) throws IOException {
        try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
            out.writeObject(value);
        }
    }

    private static Object read() throws IOException, ClassNotFoundException {
        try (ObjectInputStream in = new ObjectInputStream(System.in)) {
            return in.readObject();
        }
    }

    private static Object[] graph() {
        HashMap<String, Object> hash = new HashMap<>(32, 0.5f);
        LinkedHashMap<String, Object> insertion = new LinkedHashMap<>(4, Float.POSITIVE_INFINITY);
        GuardedMap access = new GuardedMap();
        Object shared = new Marker("shared", access);
        hash.put("c", insertion);
        hash.put("b", hash);
        hash.put("a", shared);
        hash.put(null, null);
        insertion.put("c", shared);
        insertion.put(null, access);
        insertion.put("a", hash);
        access.put("a", hash);
        access.put("b", shared);
        access.put("c", insertion);
        access.get("a");
        access.armed = true;

        LinkedHashMap<String, String> capacityBoundary = new LinkedHashMap<>(64, 1.0f);
        for (int n = 0; n < 16; n++) {
            capacityBoundary.put("key" + n, "value" + n);
        }
        return new Object[] {hash, insertion, access, shared, new HashMap<String, String>(64),
                             capacityBoundary};
    }

    @SuppressWarnings("unchecked")
    private static void check(Object[] graph) {
        HashMap<String, Object> hash = (HashMap<String, Object>) graph[0];
        LinkedHashMap<String, Object> insertion = (LinkedHashMap<String, Object>) graph[1];
        GuardedMap access = (GuardedMap) graph[2];
        Marker shared = (Marker) graph[3];
        HashMap<String, String> empty = (HashMap<String, String>) graph[4];
        System.out.println("hash=" + hash.size() + "/" + (hash.get("a") == shared) + "/"
                + (hash.get("b") == hash) + "/" + (hash.get("c") == insertion)
                + "/" + hash.containsKey(null) + "/" + (hash.get(null) == null));
        System.out.println("insertion=" + insertion.keySet() + "/" + (insertion.get("c") == shared)
                + "/" + (insertion.get(null) == access) + "/" + (insertion.get("a") == hash));
        System.out.println("access=" + access.keySet());
        System.out.println("get=" + (access.get("b") == shared) + "/" + access.keySet());
        System.out.println("marker=" + shared.name + "/" + (shared.map == access) + "/"
                + shared.sizeWhileReading + "/" + access.evictCalls);
        access.put("d", empty);
        System.out.println("added=" + access.keySet() + "/" + access.evictCalls
                + "/" + empty.isEmpty() + "/" + ((Map<?, ?>) graph[5]).size());
        for (Class<?> type : new Class<?>[] {HashMap.class, LinkedHashMap.class}) {
            ObjectStreamClass descriptor = ObjectStreamClass.lookup(type);
            System.out.print(type.getName() + "/" + descriptor.getSerialVersionUID());
            for (ObjectStreamField field : descriptor.getFields()) {
                System.out.print("/" + field.getName() + "=" + field.getTypeCode());
            }
            System.out.println();
        }
    }

    private static final class Marker implements Serializable {
        private static final long serialVersionUID = 13L;
        private final String name;
        private final GuardedMap map;
        private transient int sizeWhileReading;

        Marker(String name, GuardedMap map) {
            this.name = name;
            this.map = map;
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            sizeWhileReading = map.size();
        }
    }

    private static final class GuardedMap extends LinkedHashMap<String, Object> {
        private static final long serialVersionUID = 17L;
        private transient boolean armed;
        private transient int evictCalls;

        GuardedMap() {
            super(8, 0.5f, true);
        }

        @Override
        public Object put(String key, Object value) {
            if (armed) throw new AssertionError("serialization invoked put");
            return super.put(key, value);
        }

        @Override
        public Set<Map.Entry<String, Object>> entrySet() {
            if (armed) throw new AssertionError("serialization invoked entrySet");
            return super.entrySet();
        }

        @Override
        protected boolean removeEldestEntry(Map.Entry<String, Object> entry) {
            evictCalls++;
            return false;
        }
    }
}
